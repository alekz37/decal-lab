mod batch_select;
mod cli;
mod cuda_ffi;
mod gpu_backend;
mod gpu_engine;
mod image_io;
mod ini;
mod json_io;
mod metrics;
mod opencl_ffi;

use std::collections::{HashSet, VecDeque};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use batch_select::{
    effective_batch_limit, resolve_post_hc_overlaps, select_disjoint_batch, BatchPolicy,
};
use cli::{parse_args, CliArgs};
use gpu_engine::{
    gpu_shape_to_record, prim_index, shape_record_to_gpu, GpuEngine, GpuSession, GpuShape,
    PendingPreview, MAX_CANDIDATES_PER_STEP, NUM_PRIMS,
};
use image_io::{load_subject_mask, load_target_image_with_dims, save_preview_rgba_png};
use ini::GeneratorSettings;
use json_io::{load_resume_shapes, save_geometry_atomic, ShapeRecord};
use metrics::{compute_quality_metrics, QualityMetrics};
use gpu_backend::GpuProgram;
use serde::{Deserialize, Serialize};

fn flush_stdout() {
    let _ = io::stdout().flush();
}

fn default_output_prefix(image_path: &std::path::Path) -> PathBuf {
    let stem = image_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    image_path.with_file_name(stem)
}

fn resolve_seed(arg_seed: Option<u64>) -> u64 {
    if let Some(s) = arg_seed {
        return s;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5EED_CAFE_BABE_1234)
}

struct PreviewSlot {
    pending: Option<(Vec<u8>, u32, u32, u32, u32)>,
    stop: bool,
}

struct PreviewWorker {
    state: Arc<(Mutex<PreviewSlot>, Condvar)>,
    handle: Option<thread::JoinHandle<()>>,
}

impl PreviewWorker {
    fn new(path: PathBuf) -> Self {
        let state = Arc::new((
            Mutex::new(PreviewSlot {
                pending: None,
                stop: false,
            }),
            Condvar::new(),
        ));
        let worker_state = Arc::clone(&state);
        let handle = thread::spawn(move || loop {
            let job = {
                let mut guard = worker_state.0.lock().unwrap_or_else(|e| e.into_inner());
                while guard.pending.is_none() && !guard.stop {
                    guard = worker_state.1.wait(guard).unwrap_or_else(|e| e.into_inner());
                }
                if let Some(item) = guard.pending.take() {
                    Some(item)
                } else if guard.stop {
                    None
                } else {
                    continue;
                }
            };
            let Some((rgba, pw, ph, cur_layer, stop_at)) = job else {
                break;
            };
            match save_preview_rgba_png(&path, pw, ph, &rgba) {
                Ok(()) => {
                    println!(
                        "[{}/{}] Saved preview snapshot: {}",
                        cur_layer,
                        stop_at,
                        path.display()
                    );
                    flush_stdout();
                }
                Err(err) => {
                    eprintln!("Warning: skipped preview update: {err}");
                }
            }
        });
        Self {
            state,
            handle: Some(handle),
        }
    }

    fn submit(&self, rgba: Vec<u8>, pw: u32, ph: u32, cur_layer: u32, stop_at: u32) {
        let mut guard = self.state.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.pending = Some((rgba, pw, ph, cur_layer, stop_at));
        self.state.1.notify_one();
    }

    fn finish(&mut self) {
        {
            let mut guard = self.state.0.lock().unwrap_or_else(|e| e.into_inner());
            guard.stop = true;
            self.state.1.notify_all();
        }
        if let Some(h) = self.handle.take() {
            if h.join().is_err() {
                eprintln!("Warning: preview worker thread panicked");
            }
        }
    }
}

struct PauseController {
    state: Arc<(Mutex<bool>, Condvar)>,
}

impl PauseController {
    fn spawn_stdin_listener() -> Self {
        let state = Arc::new((Mutex::new(false), Condvar::new()));
        let bg = Arc::clone(&state);
        thread::spawn(move || {
            use std::io::BufRead;
            let stdin = std::io::stdin();
            let mut reader = std::io::BufReader::new(stdin.lock());
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => {
                        // EOF / closed pipe: never stay trapped paused.
                        if let Ok(mut paused) = bg.0.lock() {
                            if *paused {
                                *paused = false;
                                bg.1.notify_all();
                            }
                        }
                        break;
                    }
                    Ok(_) => {
                        let cmd = line.trim().to_ascii_lowercase();
                        match cmd.as_str() {
                            "pause" => {
                                if let Ok(mut paused) = bg.0.lock() {
                                    *paused = true;
                                    bg.1.notify_all();
                                }
                            }
                            "resume" => {
                                if let Ok(mut paused) = bg.0.lock() {
                                    *paused = false;
                                    bg.1.notify_all();
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        });
        Self { state }
    }

    fn wait_if_paused(
        &self,
        cur_layer: u32,
        stop_at: u32,
        out_prefix: &Path,
        shapes: &[ShapeRecord],
    ) {
        let Ok(mut paused) = self.state.0.lock() else {
            return;
        };
        if !*paused {
            return;
        }
        let pause_json = PathBuf::from(format!("{}.pause.json", out_prefix.display()));
        match save_geometry_atomic(&pause_json, shapes) {
            Ok(()) => {
                println!("[paused_json] {}", pause_json.display());
            }
            Err(err) => {
                eprintln!("Warning: could not save pause snapshot JSON: {err}");
            }
        }
        println!("[paused] layer {cur_layer}/{stop_at}");
        flush_stdout();
        while *paused {
            paused = match self.state.1.wait(paused) {
                Ok(g) => g,
                Err(e) => e.into_inner(),
            };
        }
        println!("[resumed] layer {cur_layer}/{stop_at}");
        flush_stdout();
    }
}

impl Drop for PreviewWorker {
    fn drop(&mut self) {
        self.finish();
    }
}

struct CheckpointQueue {
    queue: VecDeque<(PathBuf, Vec<ShapeRecord>, u32, u32)>,
    stop: bool,
    error: Option<String>,
}

struct CheckpointWorker {
    state: Arc<(Mutex<CheckpointQueue>, Condvar)>,
    handle: Option<thread::JoinHandle<()>>,
}

impl CheckpointWorker {
    fn new() -> Self {
        let state = Arc::new((
            Mutex::new(CheckpointQueue {
                queue: VecDeque::new(),
                stop: false,
                error: None,
            }),
            Condvar::new(),
        ));
        let worker_state = Arc::clone(&state);
        let handle = thread::spawn(move || loop {
            let job = {
                let mut guard = worker_state.0.lock().unwrap_or_else(|e| e.into_inner());
                while guard.queue.is_empty() && !guard.stop {
                    guard = worker_state.1.wait(guard).unwrap_or_else(|e| e.into_inner());
                }
                if let Some(item) = guard.queue.pop_front() {
                    Some(item)
                } else if guard.stop {
                    None
                } else {
                    continue;
                }
            };
            let Some((ckpt_path, snapshot, cur_layer, stop_at)) = job else {
                break;
            };
            match save_geometry_atomic(&ckpt_path, &snapshot) {
                Ok(()) => {
                    println!(
                        "[{}/{}] Saved geometry checkpoint: {}",
                        cur_layer,
                        stop_at,
                        ckpt_path.display()
                    );
                    flush_stdout();
                }
                Err(err) => {
                    let mut guard = worker_state.0.lock().unwrap_or_else(|e| e.into_inner());
                    if guard.error.is_none() {
                        guard.error = Some(err);
                    }
                }
            }
        });
        Self {
            state,
            handle: Some(handle),
        }
    }

    fn submit(
        &self,
        ckpt_path: PathBuf,
        snapshot: Vec<ShapeRecord>,
        cur_layer: u32,
        stop_at: u32,
    ) -> Result<(), String> {
        let mut guard = self.state.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref err) = guard.error {
            return Err(err.clone());
        }
        guard
            .queue
            .push_back((ckpt_path, snapshot, cur_layer, stop_at));
        self.state.1.notify_one();
        Ok(())
    }

    fn finish(&mut self) -> Result<(), String> {
        {
            let mut guard = self.state.0.lock().unwrap_or_else(|e| e.into_inner());
            guard.stop = true;
            self.state.1.notify_all();
        }
        if let Some(h) = self.handle.take() {
            if h.join().is_err() {
                return Err("Checkpoint worker thread panicked".to_string());
            }
        }
        let mut guard = self.state.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(err) = guard.error.take() {
            return Err(err);
        }
        Ok(())
    }
}

impl Drop for CheckpointWorker {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

struct PrimitiveBandit {
    weights: [[f32; NUM_PRIMS]; 2],
}

impl PrimitiveBandit {
    // Initial priors for [ellipse, rot_rect, tri, half_circ, right_tri, q_circ, concave, q_arc, rad_grad, lin_grad]
    // Bin 0: smooth / low coherence; Bin 1: edges / high coherence
    const PRIOR_WEIGHTS: [[f32; NUM_PRIMS]; 2] = [
        [0.46f32, 0.14, 0.06, 0.07, 0.06, 0.05, 0.03, 0.03, 0.05, 0.05],
        [0.30f32, 0.22, 0.09, 0.07, 0.09, 0.06, 0.05, 0.05, 0.02, 0.05],
    ];

    fn new() -> Self {
        Self {
            weights: Self::PRIOR_WEIGHTS,
        }
    }

    fn prim_max_weight(idx: usize) -> f32 {
        if idx >= 8 {
            0.18
        } else {
            0.50
        }
    }

    fn normalize_weights(w: &mut [f32; NUM_PRIMS]) {
        const MIN_W: f32 = 0.015;
        for (j, val) in w.iter_mut().enumerate() {
            *val = val.clamp(MIN_W, Self::prim_max_weight(j));
        }
        let mut fixed = [false; NUM_PRIMS];
        for _ in 0..NUM_PRIMS {
            let mut fixed_sum = 0.0f32;
            let mut free_sum = 0.0f32;
            for j in 0..NUM_PRIMS {
                if fixed[j] {
                    fixed_sum += w[j];
                } else {
                    free_sum += w[j];
                }
            }
            let target_free = (1.0 - fixed_sum).max(0.0);
            if free_sum <= 1e-6 {
                break;
            }
            let scale = target_free / free_sum;
            let mut any_clamped = false;
            for j in 0..NUM_PRIMS {
                if !fixed[j] {
                    let scaled = w[j] * scale;
                    let max_w = Self::prim_max_weight(j);
                    if scaled >= max_w {
                        w[j] = max_w;
                        fixed[j] = true;
                        any_clamped = true;
                    } else if scaled <= MIN_W {
                        w[j] = MIN_W;
                        fixed[j] = true;
                        any_clamped = true;
                    } else {
                        w[j] = scaled;
                    }
                }
            }
            if !any_clamped {
                break;
            }
        }
        let sum: f32 = w.iter().sum();
        if sum > 0.0 && (sum - 1.0).abs() > 1e-5 {
            for v in w.iter_mut() {
                *v /= sum;
            }
        }
    }

    fn update(&mut self, bin: usize, stype: i32, reward: f32) {
        let b = bin.min(1);
        let idx = prim_index(stype);
        let r = reward.clamp(0.5, 1.5);
        for j in 0..NUM_PRIMS {
            let target = if j == idx { r } else { 0.0 };
            self.weights[b][j] = (0.95 * self.weights[b][j] + 0.05 * target)
                .clamp(0.015, Self::prim_max_weight(j));
        }
        Self::normalize_weights(&mut self.weights[b]);
    }

    fn relax_toward_prior(&mut self, factor: f32) {
        let f = factor.clamp(0.0, 1.0);
        for b in 0..2 {
            for j in 0..NUM_PRIMS {
                self.weights[b][j] =
                    (1.0 - f) * self.weights[b][j] + f * Self::PRIOR_WEIGHTS[b][j];
            }
            Self::normalize_weights(&mut self.weights[b]);
        }
    }

    fn build_cdf(&self, enable_gradients: bool) -> [f32; 2 * NUM_PRIMS] {
        let mut cdf = [1.0f32; 2 * NUM_PRIMS];
        for b in 0..2 {
            let mut active = self.weights[b];
            if !enable_gradients {
                active[8] = 0.0;
                active[9] = 0.0;
            }
            let sum: f32 = active.iter().sum();
            let mut run = 0.0f32;
            for i in 0..NUM_PRIMS {
                run += if sum > 0.0 {
                    active[i] / sum
                } else {
                    1.0 / (NUM_PRIMS as f32)
                };
                cdf[b * NUM_PRIMS + i] = run.min(1.0);
            }
            cdf[b * NUM_PRIMS + NUM_PRIMS - 1] = 1.0;
        }
        cdf
    }
}

fn is_compact_shape(s: &GpuShape) -> bool {
    let area = ((s.bx1 - s.bx0 + 1).max(1) as i64) * ((s.by1 - s.by0 + 1).max(1) as i64);
    area <= 32768
}

#[allow(clippy::too_many_arguments)]
fn evaluate_and_verify_wave(
    session: &GpuSession<'_>,
    wave: Vec<GpuShape>,
    sample_count: usize,
    limit_k: usize,
    force_opaque_shapes: bool,
    posterize_levels: u32,
    shape_mode_i32: i32,
    effective_gradients: bool,
    effective_skew: bool,
) -> Result<Vec<GpuShape>, String> {
    if wave.is_empty() {
        return Ok(Vec::new());
    }
    let mut already_scored = Vec::new();
    let mut need_exact = Vec::new();
    for s in wave {
        if s._pad2 >= 1 {
            already_scored.push(s);
        } else {
            need_exact.push(s);
        }
    }
    let mut updated_cache: Vec<GpuShape> = Vec::new();
    if !need_exact.is_empty() {
        session.eval_exact_batch(
            &mut need_exact,
            force_opaque_shapes,
            posterize_levels,
            shape_mode_i32,
            effective_gradients,
            effective_skew,
        )?;
        for s in &mut need_exact {
            s._pad2 = if is_compact_shape(s) || s.a == 0 || !s.delta.is_finite() || s.delta >= 0.0 {
                2
            } else {
                1
            };
        }
        updated_cache.extend(need_exact.iter().copied());
    }
    already_scored.extend(need_exact);
    let mut wave = already_scored;
    wave.sort_by(|a, b| a.delta.partial_cmp(&b.delta).unwrap_or(std::cmp::Ordering::Equal));

    let giant_verify_cap = if limit_k == 1 { 12 } else { 8 };
    let giant_indices: Vec<usize> = wave
        .iter()
        .enumerate()
        .filter_map(|(idx, s)| {
            if s._pad2 >= 2 || s.a == 0 || !s.delta.is_finite() || s.delta >= 0.0 || is_compact_shape(s) {
                None
            } else {
                Some(idx)
            }
        })
        .take(giant_verify_cap)
        .collect();

    if !giant_indices.is_empty() {
        let mut giant_cands: Vec<GpuShape> = giant_indices.iter().map(|&i| wave[i]).collect();
        session.verify_exact_stride1(
            &mut giant_cands,
            force_opaque_shapes,
            posterize_levels,
            shape_mode_i32,
            effective_gradients,
            effective_skew,
        )?;
        for (idx, mut gsh) in giant_indices.into_iter().zip(giant_cands.into_iter()) {
            gsh._pad2 = 2;
            wave[idx] = gsh;
            updated_cache.push(gsh);
        }
    }

    if !updated_cache.is_empty() {
        session.scatter_exact_candidates(&updated_cache, sample_count)?;
    }

    let mut verified: Vec<GpuShape> = wave
        .into_iter()
        .filter(|s| s.a > 0 && s.delta.is_finite() && s.delta < 0.0 && s._pad2 == 2)
        .collect();
    verified.sort_by(|a, b| a.delta.partial_cmp(&b.delta).unwrap_or(std::cmp::Ordering::Equal));
    Ok(verified)
}

fn shape_label(shape_type: i32) -> &'static str {
    match shape_type {
        2 => "rotated rectangle",
        4 => "rotated triangle",
        32 => "half circle",
        64 => "right triangle",
        65 => "quarter circle",
        66 => "concave corner",
        67 => "quarter arc",
        68 => "radial gradient",
        69 => "linear gradient",
        _ => "rotated ellipse",
    }
}

#[derive(Debug, Deserialize)]
struct BatchManifest {
    jobs: Vec<BatchJob>,
}

#[derive(Debug, Deserialize)]
struct BatchJob {
    id: Option<String>,
    image: PathBuf,
    settings: Option<PathBuf>,
    output: Option<PathBuf>,
    preview: Option<PathBuf>,
    resume: Option<PathBuf>,
    seed: Option<u64>,
    batch_k: Option<usize>,
    importance_ratio: Option<f32>,
    shape_mode: Option<String>,
    perceptual_weight: Option<f32>,
    enable_gradients: Option<bool>,
    enable_skew: Option<bool>,
    prune_passes: Option<u32>,
    post_polish: Option<bool>,
    subject_mask: Option<PathBuf>,
    subject_detail: Option<f32>,
    bg_detail: Option<f32>,
    metrics: Option<bool>,
}

#[derive(Debug, Serialize)]
struct JobResult {
    id: Option<String>,
    image: String,
    width: u32,
    height: u32,
    layers: u32,
    elapsed_s: f64,
    metrics: Option<QualityMetrics>,
}

fn run_single_job(
    engine: &GpuEngine,
    program: &GpuProgram<'_>,
    args: &CliArgs,
    job_id: Option<String>,
) -> Result<JobResult, String> {
    let job_t0 = Instant::now();
    let settings = if let Some(ref sp) = args.settings_path {
        GeneratorSettings::from_ini_file(sp)?
    } else {
        GeneratorSettings::default()
    };

    let seed = resolve_seed(args.seed);

    let preloaded_resume = if let Some(ref resume_path) = args.resume_path {
        Some(load_resume_shapes(resume_path)?)
    } else {
        None
    };
    let forced_dims = preloaded_resume.as_ref().and_then(|resumed| {
        let bg = &resumed[0];
        if bg.shape_type == 1 && bg.data.len() >= 4 && bg.data[2] > 0.0 && bg.data[3] > 0.0 {
            Some((bg.data[2].round() as u32, bg.data[3].round() as u32))
        } else {
            None
        }
    });

    let allow_upscale = args.resume_path.is_none() && !args.render_only;
    let loaded_img = load_target_image_with_dims(
        &args.image_path,
        settings.max_resolution,
        allow_upscale,
        forced_dims,
    )?;
    println!(
        "Loaded image: {} ({}x{}), transparency={}",
        args.image_path.display(),
        loaded_img.width,
        loaded_img.height,
        loaded_img.has_transparency
    );
    let effective_shape_mode = args
        .shape_mode
        .as_deref()
        .unwrap_or(&settings.shape_mode)
        .to_ascii_lowercase();
    let shape_mode_i32: i32 = match effective_shape_mode.as_str() {
        "ellipses" | "ellipse" => 0,
        "rectangles" | "rectangle" | "rects" => 2,
        "triangles" | "triangle" => 3,
        "semicircles" | "semicircle" | "half_circles" | "halfcircles" | "half_circle" => 4,
        "right_triangles" | "right_triangle" | "righttriangles" => 5,
        "quarter_circles" | "quarter_circle" | "quartercircles" => 6,
        "concave_corners" | "concave_corner" | "concavecorners" | "spandrels" => 7,
        "quarter_arcs" | "quarter_arc" | "quarterarcs" | "arcs" => 8,
        "gradients" | "gradient" => 9,
        "solid_dynamic" | "solids" | "solid" => 10,
        _ => 1,
    };

    let effective_batch_k = args.batch_k.unwrap_or(settings.batch_k).min(16);
    let effective_perceptual_weight = args
        .perceptual_weight
        .unwrap_or(settings.perceptual_weight)
        .clamp(0.0, 2.0);
    let effective_gradients = args.enable_gradients.unwrap_or(settings.enable_gradients);
    let effective_skew = args.enable_skew.unwrap_or(settings.enable_skew);
    let effective_prune_passes = args.prune_passes.unwrap_or(settings.prune_passes);
    let effective_post_polish = args.post_polish.unwrap_or(settings.post_polish);
    let subject_mask_data = if let Some(ref mask_path) = args.subject_mask {
        Some(load_subject_mask(mask_path, loaded_img.width, loaded_img.height)?)
    } else {
        None
    };
    let has_subject_focus = subject_mask_data.is_some();
    let effective_subject_detail = args
        .subject_detail
        .unwrap_or(settings.subject_detail)
        .clamp(0.5, 4.0);
    let effective_bg_detail = args
        .bg_detail
        .unwrap_or(settings.bg_detail)
        .clamp(0.20, 1.50);

    println!(
        "Settings: stopAt={} randomSamples={} mutatedSamples={} batchK={} shapeMode={} perceptualWeight={:.2} gradients={} skew={} subjectFocus={} subjectDetail={:.2} bgDetail={:.2}",
        settings.stop_at,
        settings.random_samples,
        settings.mutated_samples,
        effective_batch_k,
        effective_shape_mode,
        effective_perceptual_weight,
        effective_gradients,
        effective_skew,
        if has_subject_focus { "on" } else { "off" },
        effective_subject_detail,
        effective_bg_detail
    );
    println!("Scoring mode: Oklab/DeltaE with GPU-computed optimal color (negative = better)");
    flush_stdout();

    let is_resumed = args.resume_path.is_some();
    let mut shapes: Vec<ShapeRecord> = Vec::new();
    let bg_color = if let Some(resumed) = preloaded_resume {
        let bg = resumed[0].color;
        shapes = resumed;
        bg
    } else {
        let bg = loaded_img.background_color;
        shapes.push(ShapeRecord {
            shape_type: 1,
            data: vec![0.0, 0.0, loaded_img.width as f64, loaded_img.height as f64],
            color: bg,
            score: 0.0,
        });
        bg
    };
    let resume_prefix_drawables = shapes.len().saturating_sub(1);

    let stop_at = settings.stop_at;
    let has_progressive_weights =
        !is_resumed && (effective_perceptual_weight > 0.0 || has_subject_focus) && stop_at >= 100;
    let initial_pw_stage = if has_progressive_weights {
        effective_perceptual_weight * 0.35
    } else {
        effective_perceptual_weight
    };
    let initial_stage_alpha = if has_progressive_weights { 0.30 } else { 1.0 };
    let mut pw_stage_level: u8 = if has_progressive_weights { 0 } else { 2 };

    let has_profile = env::var_os("DECAL_LAB_PROFILE").is_some();
    let mut prof_init = Duration::ZERO;
    let mut prof_eval = Duration::ZERO;
    let mut prof_exact = Duration::ZERO;
    let mut prof_hc = Duration::ZERO;
    let mut prof_rast = Duration::ZERO;
    let mut prof_err_grid = Duration::ZERO;
    let mut prof_prune = Duration::ZERO;
    let mut prof_polish = Duration::ZERO;
    let mut prof_io = Duration::ZERO;
    let mut prof_iters = 0u32;

    let session = engine.init_session(
        program,
        &loaded_img,
        bg_color,
        settings.error_grid_size,
        initial_pw_stage,
        subject_mask_data.as_deref(),
        effective_subject_detail,
        effective_bg_detail,
        initial_stage_alpha,
    )?;
    if has_profile {
        let _ = engine.ctx.finish();
        prof_init = job_t0.elapsed();
    }

    if shapes.len() > 1 {
        let gpu_resumed: Vec<GpuShape> = shapes[1..]
            .iter()
            .filter_map(|s| shape_record_to_gpu(s, loaded_img.width as i32, loaded_img.height as i32))
            .collect();
        session.rasterize_shapes(&gpu_resumed)?;
    }

    if args.render_only {
        if let Some(ref prev_path) = args.preview_path {
            let (pw, ph, rgba) =
                session.read_preview_rgba(settings.max_preview_size, loaded_img.has_transparency)?;
            save_preview_rgba_png(prev_path, pw, ph, &rgba)?;
            println!("[0/0] Saved preview snapshot: {}", prev_path.display());
        }
        flush_stdout();
        return Ok(JobResult {
            id: job_id,
            image: args.image_path.display().to_string(),
            width: loaded_img.width,
            height: loaded_img.height,
            layers: shapes.len().saturating_sub(1) as u32,
            elapsed_s: job_t0.elapsed().as_secs_f64(),
            metrics: None,
        });
    }

    let out_prefix = args
        .output_prefix
        .clone()
        .unwrap_or_else(|| default_output_prefix(&args.image_path));

    let has_transparency = loaded_img.has_transparency;
    let mut preview_worker = args
        .preview_path
        .as_ref()
        .map(|prev_path| PreviewWorker::new(prev_path.clone()));
    let mut checkpoint_worker = CheckpointWorker::new();
    let mut pending_preview: Option<PendingPreview<'_>> = None;

    let mut cur_layer = (shapes.len().saturating_sub(1)) as u32;
    let policy = BatchPolicy::default();
    let mut saved_checkpoints: HashSet<u32> = HashSet::new();
    let mut cull_stage = 0u8;
    let mut last_preview_write: Option<Instant> = None;
    let mut last_preview_layer: Option<u32> = None;

    if cur_layer < stop_at && args.importance_ratio > 0.0 {
        let t_eg = if has_profile { Some(Instant::now()) } else { None };
        session.update_error_grid_and_cdf(None)?;
        if let Some(t) = t_eg {
            let _ = engine.ctx.finish();
            prof_err_grid += t.elapsed();
        }
    }

    let mut consecutive_misses = 0u32;
    let mut last_committed_shapes: Vec<GpuShape> = Vec::new();
    let mut bandit = PrimitiveBandit::new();
    let mut cdf_buf = bandit.build_cdf(effective_gradients && shape_mode_i32 != 10);
    session.update_prim_cdf(&cdf_buf)?;

    let pause_ctrl = PauseController::spawn_stdin_listener();

    while cur_layer < stop_at {
        pause_ctrl.wait_if_paused(cur_layer, stop_at, &out_prefix, &shapes);
        if pending_preview.as_ref().is_some_and(|p| p.is_ready()) {
            if let Some(prev) = pending_preview.take() {
                let (pw, ph, rgba, pl, ps) = prev.finish()?;
                if let Some(ref worker) = preview_worker {
                    worker.submit(rgba, pw, ph, pl, ps);
                }
            }
        }
        // Contribution-threshold occlusion pruning on fresh (non-resumed) runs.
        if !is_resumed && effective_prune_passes > 0 && stop_at >= 200 {
            let trigger = if effective_prune_passes >= 3 {
                (cull_stage == 0 && cur_layer >= (stop_at * 55) / 100)
                    || (cull_stage == 1 && cur_layer >= (stop_at * 80) / 100)
                    || (cull_stage == 2 && cur_layer >= (stop_at * 94) / 100)
            } else {
                (cull_stage == 0 && cur_layer >= (stop_at * 60) / 100)
                    || (cull_stage == 1 && effective_prune_passes >= 2 && cur_layer >= (stop_at * 88) / 100)
            };
            if trigger {
                let t_pr = if has_profile { Some(Instant::now()) } else { None };
                cull_stage += 1;
                let gpu_drawables: Vec<GpuShape> = shapes[1..]
                    .iter()
                    .filter_map(|s| {
                        shape_record_to_gpu(s, loaded_img.width as i32, loaded_img.height as i32)
                    })
                    .collect();
                if gpu_drawables.len() == shapes.len() - 1 && !gpu_drawables.is_empty() {
                    let step_px = 1i32;
                    let stats = session.compute_layer_contributions(&gpu_drawables, step_px)?;
                    let recent_guard = (gpu_drawables.len() * 88) / 100;
                    // Strictly lossless threshold: 0 visible pixels OR < 1.0 effective pixel across <= 3 px
                    let min_contrib = 256u32;
                    let mut cull_mask = vec![false; gpu_drawables.len()];
                    let mut lossless_mask = vec![false; gpu_drawables.len()];
                    let mut accepted_boxes: Vec<GpuShape> = Vec::new();
                    let mut weak_pool: Vec<(usize, u32, u32)> = Vec::new();
                    for (idx, &(contrib_q, vis_px)) in stats.iter().enumerate() {
                        let is_invisible = vis_px == 0;
                        let is_low_impact = idx < recent_guard && contrib_q < min_contrib && vis_px <= 3;
                        if is_invisible || is_low_impact {
                            cull_mask[idx] = true;
                            lossless_mask[idx] = true;
                            if is_low_impact {
                                accepted_boxes.push(gpu_drawables[idx]);
                            }
                        } else if idx < recent_guard && vis_px <= 160 && contrib_q < 4096 {
                            weak_pool.push((idx, contrib_q, vis_px));
                        }
                    }

                    let mut any_weak_culled = false;
                    if !weak_pool.is_empty() {
                        weak_pool.sort_by_key(|&(_, cq, _)| cq);
                        weak_pool.truncate(64);
                        let cand_indices: Vec<i32> = weak_pool.iter().map(|&(idx, _, _)| idx as i32).collect();
                        let expected_vis: Vec<u32> = weak_pool.iter().map(|&(_, _, vp)| vp).collect();
                        let deltas = session.compute_layer_removal_deltas(
                            &gpu_drawables,
                            &cand_indices,
                            &expected_vis,
                        )?;
                        let max_weak = ((stop_at / 50) as usize).clamp(4, 20);
                        let mut weak_culled_count = 0usize;
                        for (&(idx, _, _), &rem_delta) in weak_pool.iter().zip(deltas.iter()) {
                            if weak_culled_count >= max_weak {
                                break;
                            }
                            if rem_delta.is_finite() && rem_delta <= 0.0 {
                                let sh = gpu_drawables[idx];
                                let overlaps = accepted_boxes.iter().any(|k| {
                                    !(sh.bx1 < k.bx0 || k.bx1 < sh.bx0 || sh.by1 < k.by0 || k.by1 < sh.by0)
                                });
                                if !overlaps {
                                    cull_mask[idx] = true;
                                    accepted_boxes.push(sh);
                                    weak_culled_count += 1;
                                    any_weak_culled = true;
                                }
                            }
                        }
                    }

                    let mut kept_records = Vec::with_capacity(shapes.len());
                    let mut kept_gpu = Vec::with_capacity(gpu_drawables.len());
                    kept_records.push(shapes[0].clone());
                    for (idx, &culled_flag) in cull_mask.iter().enumerate() {
                        if !culled_flag {
                            kept_records.push(shapes[idx + 1].clone());
                            kept_gpu.push(gpu_drawables[idx]);
                        }
                    }
                    let mut culled = shapes.len() - kept_records.len();
                    if culled > 0 {
                        let err_before = if any_weak_culled {
                            Some(session.compute_total_canvas_error()?)
                        } else {
                            None
                        };
                        session.reset_canvas_and_rasterize(bg_color, &kept_gpu)?;
                        if let Some(e0) = err_before {
                            let e1 = session.compute_total_canvas_error()?;
                            if e1 > e0 + 1e-3 {
                                kept_records.clear();
                                kept_gpu.clear();
                                kept_records.push(shapes[0].clone());
                                for (idx, &lossless_culled) in lossless_mask.iter().enumerate() {
                                    if !lossless_culled {
                                        kept_records.push(shapes[idx + 1].clone());
                                        kept_gpu.push(gpu_drawables[idx]);
                                    }
                                }
                                culled = shapes.len() - kept_records.len();
                                session.reset_canvas_and_rasterize(bg_color, &kept_gpu)?;
                            }
                        }
                        if culled > 0 {
                            shapes = kept_records;
                            cur_layer = shapes.len().saturating_sub(1) as u32;
                            if args.importance_ratio > 0.0 {
                                session.update_error_grid_and_cdf(None)?;
                            }
                            last_committed_shapes.clear();
                            println!(
                                "[{}/{}] Recycled {} occluded/low-impact layer(s)",
                                cur_layer, stop_at, culled
                            );
                            flush_stdout();
                        }
                    }
                }
                if let Some(t) = t_pr {
                    let _ = engine.ctx.finish();
                    prof_prune += t.elapsed();
                }
            }
        }

        // Progressive perceptual & subject weighting: gentle early structure, full crisp edges & subject focus mid-to-late.
        if pw_stage_level < 2 && (effective_perceptual_weight > 0.0 || has_subject_focus) && stop_at >= 100 {
            let next_level = if cur_layer >= (stop_at * 40) / 100 {
                2
            } else if cur_layer >= (stop_at * 18) / 100 {
                1
            } else {
                0
            };
            if next_level > pw_stage_level {
                pw_stage_level = next_level;
                let (stage_pw, stage_alpha) = if pw_stage_level == 1 {
                    (effective_perceptual_weight * 0.70, 0.70)
                } else {
                    (effective_perceptual_weight, 1.00)
                };
                session.update_perceptual_weight_stage(
                    stage_pw,
                    effective_subject_detail,
                    effective_bg_detail,
                    stage_alpha,
                )?;
                if args.importance_ratio > 0.0 {
                    session.update_error_grid_and_cdf(None)?;
                }
                last_committed_shapes.clear();
            }
        }

        let next_cp = settings
            .save_at
            .range((cur_layer + 1)..)
            .find(|cp| !saved_checkpoints.contains(cp))
            .copied();
        let limit_k = effective_batch_limit(effective_batch_k, cur_layer, stop_at, next_cp);
        let raw_samples = settings.effective_random_samples(cur_layer) as usize;
        let sample_count = raw_samples.clamp(16384, MAX_CANDIDATES_PER_STEP);

        let attempt_seed = seed
            .wrapping_add((consecutive_misses as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            .wrapping_add((cull_stage as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
        let step_importance_ratio = if consecutive_misses >= 4 {
            args.importance_ratio * 0.5
        } else {
            args.importance_ratio
        };
        let t_ev = if has_profile {
            prof_iters += 1;
            Some(Instant::now())
        } else {
            None
        };
        let dirty_opt = if consecutive_misses == 0 && !last_committed_shapes.is_empty() {
            Some(last_committed_shapes.as_slice())
        } else {
            None
        };
        let mut candidates = session.evaluate_candidates(
            sample_count,
            cur_layer,
            stop_at,
            step_importance_ratio,
            settings.force_opaque_shapes,
            settings.posterize_levels,
            attempt_seed,
            shape_mode_i32,
            effective_gradients,
            effective_skew,
            dirty_opt,
        )?;
        if let Some(t) = t_ev {
            prof_eval += t.elapsed();
        }

        candidates.retain(|s| s.a > 0 && s.delta.is_finite() && s.delta < 0.0);
        candidates.sort_by(|a, b| a.delta.partial_cmp(&b.delta).unwrap_or(std::cmp::Ordering::Equal));
        let exact_cap = if limit_k == 1 { 64 } else { 112 };
        let min_compact = 32usize;
        let (exact_wave, overflow) = if candidates.len() <= exact_cap {
            (candidates, Vec::new())
        } else {
            let mut selected = vec![false; candidates.len()];
            let mut wave = Vec::with_capacity(exact_cap);
            let mut compact_picked = 0usize;
            for (i, c) in candidates.iter().enumerate() {
                if compact_picked >= min_compact {
                    break;
                }
                if is_compact_shape(c) {
                    selected[i] = true;
                    wave.push(*c);
                    compact_picked += 1;
                }
            }
            for (i, c) in candidates.iter().enumerate() {
                if wave.len() >= exact_cap {
                    break;
                }
                if !selected[i] {
                    selected[i] = true;
                    wave.push(*c);
                }
            }
            wave.sort_by(|a, b| a.delta.partial_cmp(&b.delta).unwrap_or(std::cmp::Ordering::Equal));
            let mut rem_compact = Vec::new();
            let mut rem_large = Vec::new();
            for (i, c) in candidates.into_iter().enumerate() {
                if !selected[i] {
                    if is_compact_shape(&c) {
                        rem_compact.push(c);
                    } else {
                        rem_large.push(c);
                    }
                }
            }
            rem_compact.extend(rem_large);
            (wave, rem_compact)
        };

        let t_ex = if has_profile { Some(Instant::now()) } else { None };
        let mut verified = evaluate_and_verify_wave(
            &session,
            exact_wave,
            sample_count,
            limit_k,
            settings.force_opaque_shapes,
            settings.posterize_levels,
            shape_mode_i32,
            effective_gradients,
            effective_skew,
        )?;

        if verified.is_empty() && !overflow.is_empty() {
            let fallback_wave: Vec<GpuShape> = overflow.into_iter().take(128).collect();
            verified = evaluate_and_verify_wave(
                &session,
                fallback_wave,
                sample_count,
                limit_k,
                settings.force_opaque_shapes,
                settings.posterize_levels,
                shape_mode_i32,
                effective_gradients,
                effective_skew,
            )?;
        }
        if let Some(t) = t_ex {
            prof_exact += t.elapsed();
        }

        let mut picked = select_disjoint_batch(
            &verified,
            limit_k,
            loaded_img.width,
            loaded_img.height,
            policy,
        );
        if picked.is_empty() {
            consecutive_misses += 1;
            last_committed_shapes.clear();
            if shape_mode_i32 == 1 || shape_mode_i32 == 10 {
                bandit.relax_toward_prior(0.35);
                cdf_buf = bandit.build_cdf(effective_gradients && shape_mode_i32 != 10);
                session.update_prim_cdf(&cdf_buf)?;
            }
            if consecutive_misses >= 12 {
                break;
            }
            continue;
        }

        if settings.mutated_samples > 0 {
            let pre_hc = picked.clone();
            let t_hc = if has_profile { Some(Instant::now()) } else { None };
            session.hill_climb_batch(
                &mut picked,
                settings.mutated_samples,
                settings.force_opaque_shapes,
                settings.posterize_levels,
                attempt_seed,
                cur_layer,
                shape_mode_i32,
                effective_gradients,
                effective_skew,
            )?;
            if let Some(t) = t_hc {
                prof_hc += t.elapsed();
            }
            for (p, orig) in picked.iter_mut().zip(pre_hc.iter()) {
                if !(p.a > 0 && p.delta.is_finite() && p.delta < orig.delta) {
                    *p = *orig;
                }
            }
        }

        picked.retain(|s| s.a > 0 && s.delta.is_finite() && s.delta < 0.0);
        if !is_resumed && has_transparency && cur_layer >= (stop_at * 75) / 100 && stop_at >= 200 {
            picked.retain(|s| s.delta <= -1.0);
        }
        resolve_post_hc_overlaps(&mut picked);
        if picked.len() > limit_k {
            picked.truncate(limit_k);
        }
        if picked.is_empty() {
            consecutive_misses += 1;
            last_committed_shapes.clear();
            if shape_mode_i32 == 1 || shape_mode_i32 == 10 {
                bandit.relax_toward_prior(0.35);
                cdf_buf = bandit.build_cdf(effective_gradients && shape_mode_i32 != 10);
                session.update_prim_cdf(&cdf_buf)?;
            }
            if consecutive_misses >= 12 {
                break;
            }
            continue;
        }
        consecutive_misses = 0;

        if shape_mode_i32 == 1 || shape_mode_i32 == 10 {
            for sh in &picked {
                let bin = if sh._pad0 > 380 { 1 } else { 0 };
                bandit.update(bin, sh.shape_type, 1.0);
            }
            cdf_buf = bandit.build_cdf(effective_gradients && shape_mode_i32 != 10);
            session.update_prim_cdf(&cdf_buf)?;
        }

        let t_ra = if has_profile { Some(Instant::now()) } else { None };
        session.rasterize_shapes(&picked)?;
        if let Some(t) = t_ra {
            let _ = engine.ctx.finish();
            prof_rast += t.elapsed();
        }
        last_committed_shapes = picked.clone();
        if args.importance_ratio > 0.0 && cur_layer + (picked.len() as u32) < stop_at {
            let t_eg = if has_profile { Some(Instant::now()) } else { None };
            session.update_error_grid_and_cdf(Some(&picked))?;
            if let Some(t) = t_eg {
                let _ = engine.ctx.finish();
                prof_err_grid += t.elapsed();
            }
        }

        let mut need_preview = false;
        for sh in &picked {
            cur_layer += 1;
            shapes.push(gpu_shape_to_record(sh));
            let label = shape_label(sh.shape_type);
            println!(
                "[{}/{}] Added {} #{} (delta {:.6})",
                cur_layer, stop_at, label, cur_layer, sh.delta
            );
            if settings.save_at.contains(&cur_layer) && !saved_checkpoints.contains(&cur_layer) {
                saved_checkpoints.insert(cur_layer);
                let ckpt_path =
                    PathBuf::from(format!("{}.{}.json", out_prefix.display(), cur_layer));
                checkpoint_worker.submit(ckpt_path, shapes.clone(), cur_layer, stop_at)?;
            }
            if settings.preview_every > 0
                && (cur_layer % settings.preview_every == 0 || cur_layer == stop_at)
            {
                need_preview = true;
            }
        }
        if need_preview {
            if let Some(ref worker) = preview_worker {
                let allow_write = cur_layer == stop_at
                    || last_preview_write
                        .map(|t| t.elapsed() >= Duration::from_millis(300))
                        .unwrap_or(true);
                if allow_write {
                    if let Some(prev) = pending_preview.take() {
                        let (pw, ph, rgba, pl, ps) = prev.finish()?;
                        worker.submit(rgba, pw, ph, pl, ps);
                    }
                    pending_preview = Some(session.enqueue_preview_rgba(
                        settings.max_preview_size,
                        has_transparency,
                        cur_layer,
                        stop_at,
                    )?);
                    last_preview_write = Some(Instant::now());
                    last_preview_layer = Some(cur_layer);
                }
            }
        }
        flush_stdout();
    }

    if let Some(prev) = pending_preview.take() {
        let (pw, ph, rgba, pl, ps) = prev.finish()?;
        if let Some(ref worker) = preview_worker {
            worker.submit(rgba, pw, ph, pl, ps);
        }
    }

    // Post-pass in-place Oklab color polish (strictly preserving resume prefix)
    if effective_post_polish && shapes.len() > resume_prefix_drawables + 1 && stop_at >= 50 {
        let t_po = if has_profile { Some(Instant::now()) } else { None };
        let mut gpu_drawables: Vec<GpuShape> = shapes[1..]
            .iter()
            .filter_map(|s| {
                shape_record_to_gpu(s, loaded_img.width as i32, loaded_img.height as i32)
            })
            .collect();
        if gpu_drawables.len() == shapes.len() - 1 {
            let changed = session.post_polish_colors(
                bg_color,
                &mut gpu_drawables,
                resume_prefix_drawables,
                settings.posterize_levels,
            )?;
            if changed > 0 {
                for (i, gsh) in gpu_drawables.iter().enumerate().skip(resume_prefix_drawables) {
                    shapes[i + 1].color = [gsh.r, gsh.g, gsh.b, gsh.a];
                }
                last_preview_layer = None;
                println!("[{}/{}] Post-pass color polish refined {} layer(s)", cur_layer, stop_at, changed);
                flush_stdout();
            }
        }
        if let Some(t) = t_po {
            let _ = engine.ctx.finish();
            prof_polish += t.elapsed();
        }
    }

    let t_io = if has_profile { Some(Instant::now()) } else { None };
    checkpoint_worker.finish()?;
    if saved_checkpoints.contains(&cur_layer) && cur_layer == stop_at {
        let final_ckpt = PathBuf::from(format!("{}.{}.json", out_prefix.display(), cur_layer));
        save_geometry_atomic(&final_ckpt, &shapes)?;
    }
    let final_json = PathBuf::from(format!("{}.json", out_prefix.display()));
    save_geometry_atomic(&final_json, &shapes)?;
    let pause_json = PathBuf::from(format!("{}.pause.json", out_prefix.display()));
    if pause_json.is_file() {
        let _ = std::fs::remove_file(&pause_json);
    }

    if let Some(ref mut worker) = preview_worker {
        if last_preview_layer != Some(cur_layer) {
            let (pw, ph, rgba) =
                session.read_preview_rgba(settings.max_preview_size, has_transparency)?;
            worker.submit(rgba, pw, ph, cur_layer, stop_at);
        }
        worker.finish();
    }
    if let Some(t) = t_io {
        prof_io += t.elapsed();
    }

    let elapsed_s = job_t0.elapsed().as_secs_f64();
    if has_profile {
        println!(
            "PROFILE_MS: total={:.1} iters={} init={:.1} eval={:.1} exact={:.1} hc={:.1} rast={:.1} err_grid={:.1} prune={:.1} polish={:.1} io={:.1}",
            elapsed_s * 1000.0,
            prof_iters,
            prof_init.as_secs_f64() * 1000.0,
            prof_eval.as_secs_f64() * 1000.0,
            prof_exact.as_secs_f64() * 1000.0,
            prof_hc.as_secs_f64() * 1000.0,
            prof_rast.as_secs_f64() * 1000.0,
            prof_err_grid.as_secs_f64() * 1000.0,
            prof_prune.as_secs_f64() * 1000.0,
            prof_polish.as_secs_f64() * 1000.0,
            prof_io.as_secs_f64() * 1000.0
        );
    }
    let quality_metrics = if args.metrics {
        let (rw, rh, rendered_rgba) = session.read_preview_rgba(0, false)?;
        let m = compute_quality_metrics(&loaded_img.rgba, &rendered_rgba, rw, rh);
        if let Ok(json_str) = serde_json::to_string(&m) {
            println!("METRICS_JSON:{json_str}");
        }
        Some(m)
    } else {
        None
    };
    flush_stdout();

    Ok(JobResult {
        id: job_id,
        image: args.image_path.display().to_string(),
        width: loaded_img.width,
        height: loaded_img.height,
        layers: cur_layer,
        elapsed_s,
        metrics: quality_metrics,
    })
}

fn run() -> Result<(), String> {
    let raw_args: Vec<String> = env::args().collect();
    let Some(args) = parse_args(&raw_args)? else {
        return Ok(());
    };

    if args.backend != "opencl" && args.backend != "cuda" && args.backend != "auto" {
        return Err(format!(
            "unsupported backend '{}'; decal-lab-engine supports 'auto', 'opencl', 'cuda'",
            args.backend
        ));
    }

    println!("Version: decal-lab-engine v0.4.0");
    flush_stdout();

    let engine = GpuEngine::new(&args.backend)?;
    let program = engine.build_program()?;

    if let Some(ref manifest_path) = args.batch_manifest {
        let raw = fs::read_to_string(manifest_path).map_err(|e| {
            format!(
                "failed to read batch manifest '{}': {e}",
                manifest_path.display()
            )
        })?;
        let manifest: BatchManifest = serde_json::from_str(&raw).map_err(|e| {
            format!(
                "failed to parse batch manifest '{}': {e}",
                manifest_path.display()
            )
        })?;
        let mut results = Vec::with_capacity(manifest.jobs.len());
        for (idx, job) in manifest.jobs.into_iter().enumerate() {
            let job_id = job.id.clone();
            let job_id_marker = job_id.clone().unwrap_or_else(|| idx.to_string());
            let job_args = CliArgs {
                image_path: job.image,
                settings_path: job.settings.or_else(|| args.settings_path.clone()),
                output_prefix: job.output,
                preview_path: job.preview,
                resume_path: job.resume,
                profile: args.profile.clone(),
                seed: job.seed.or(args.seed),
                backend: args.backend.clone(),
                batch_k: job.batch_k.or(args.batch_k),
                importance_ratio: job.importance_ratio.unwrap_or(args.importance_ratio),
                shape_mode: job.shape_mode.or_else(|| args.shape_mode.clone()),
                perceptual_weight: job.perceptual_weight.or(args.perceptual_weight),
                enable_gradients: job.enable_gradients.or(args.enable_gradients),
                enable_skew: job.enable_skew.or(args.enable_skew),
                prune_passes: job.prune_passes.or(args.prune_passes),
                post_polish: job.post_polish.or(args.post_polish),
                subject_mask: job.subject_mask.or_else(|| args.subject_mask.clone()),
                subject_detail: job
                    .subject_detail
                    .map(|v| v.clamp(0.5, 4.0))
                    .or(args.subject_detail),
                bg_detail: job
                    .bg_detail
                    .map(|v| v.clamp(0.20, 1.50))
                    .or(args.bg_detail),
                render_only: args.render_only,
                metrics: job.metrics.unwrap_or(args.metrics),
                batch_manifest: None,
            };
            println!("BATCH_JOB_START:{idx}:{job_id_marker}");
            flush_stdout();
            let res = run_single_job(&engine, &program, &job_args, job_id)?;
            println!("BATCH_JOB_DONE:{idx}:{job_id_marker}");
            flush_stdout();
            results.push(res);
        }
        let batch_json = serde_json::to_string(&results)
            .map_err(|e| format!("failed to serialize batch results: {e}"))?;
        println!("BATCH_RESULTS_JSON:{batch_json}");
    } else {
        let _ = run_single_job(&engine, &program, &args, None)?;
    }

    println!("FINISHED");
    flush_stdout();
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("Error: {err}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bandit_caps_gradient_dominance() {
        let mut bandit = PrimitiveBandit::new();
        for _ in 0..100 {
            bandit.update(0, 69, 1.0);
        }
        assert!(
            bandit.weights[0][9] <= 0.20,
            "linear gradient weight {} exceeded cap",
            bandit.weights[0][9]
        );
        let sum: f32 = bandit.weights[0].iter().sum();
        assert!((sum - 1.0).abs() < 1e-4, "weights sum {sum} != 1.0");
    }

    #[test]
    fn bandit_relax_toward_prior_restores_diversity() {
        let mut bandit = PrimitiveBandit::new();
        for _ in 0..100 {
            bandit.update(0, 69, 1.0);
        }
        let skewed_grad = bandit.weights[0][9];
        let skewed_ell = bandit.weights[0][0];
        bandit.relax_toward_prior(0.35);
        assert!(bandit.weights[0][9] < skewed_grad);
        assert!(bandit.weights[0][0] > skewed_ell);
        let sum: f32 = bandit.weights[0].iter().sum();
        assert!((sum - 1.0).abs() < 1e-4, "weights sum {sum} != 1.0");
    }

    #[test]
    fn checkpoint_worker_saves_fifo_and_surfaces_errors() {
        let dir = std::env::temp_dir().join(format!("fp_ckpt_worker_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let p1 = dir.join("out.10.json");
        let p2 = dir.join("out.20.json");
        let s1 = vec![ShapeRecord {
            shape_type: 1,
            data: vec![0.0, 0.0, 10.0, 10.0],
            color: [1, 2, 3, 255],
            score: 0.0,
        }];
        let mut s2 = s1.clone();
        s2.push(ShapeRecord {
            shape_type: 16,
            data: vec![5.0, 5.0, 3.0, 2.0, 0.0],
            color: [4, 5, 6, 200],
            score: -1.5,
        });

        let mut worker = CheckpointWorker::new();
        worker.submit(p1.clone(), s1.clone(), 10, 20).unwrap();
        worker.submit(p2.clone(), s2.clone(), 20, 20).unwrap();
        worker.finish().unwrap();

        assert_eq!(load_resume_shapes(&p1).unwrap(), s1);
        assert_eq!(load_resume_shapes(&p2).unwrap(), s2);

        // Error propagation: parent path is a regular file so create_dir_all/File::create fails.
        let blocking_file = dir.join("not_a_dir");
        fs::write(&blocking_file, b"x").unwrap();
        let bad_path = blocking_file.join("out.30.json");
        let mut err_worker = CheckpointWorker::new();
        err_worker.submit(bad_path, s1, 30, 30).unwrap();
        assert!(err_worker.finish().is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
