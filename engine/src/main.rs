mod batch_select;
mod cli;
mod gpu_engine;
mod image_io;
mod ini;
mod json_io;
mod opencl_ffi;

use std::collections::HashSet;
use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use batch_select::{effective_batch_limit, select_disjoint_batch, BatchPolicy};
use cli::parse_args;
use gpu_engine::{
    gpu_shape_to_record, shape_record_to_gpu, GpuEngine, GpuShape, MAX_CANDIDATES_PER_STEP,
};
use image_io::{load_target_image_with_dims, save_preview_rgba_png};
use ini::GeneratorSettings;
use json_io::{load_resume_shapes, save_geometry_atomic, ShapeRecord};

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
                let mut guard = worker_state.0.lock().unwrap();
                while guard.pending.is_none() && !guard.stop {
                    guard = worker_state.1.wait(guard).unwrap();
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
        let mut guard = self.state.0.lock().unwrap();
        guard.pending = Some((rgba, pw, ph, cur_layer, stop_at));
        self.state.1.notify_one();
    }

    fn finish(&mut self) {
        {
            let mut guard = self.state.0.lock().unwrap();
            guard.stop = true;
            self.state.1.notify_all();
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for PreviewWorker {
    fn drop(&mut self) {
        self.finish();
    }
}

fn run() -> Result<(), String> {
    let raw_args: Vec<String> = env::args().collect();
    let Some(args) = parse_args(&raw_args)? else {
        return Ok(());
    };

    if args.backend != "opencl" && args.backend != "auto" {
        return Err(format!(
            "unsupported backend '{}'; forza-painter-turbo supports 'opencl'",
            args.backend
        ));
    }

    let settings = if let Some(ref sp) = args.settings_path {
        GeneratorSettings::from_ini_file(sp)?
    } else {
        GeneratorSettings::default()
    };

    let seed = resolve_seed(args.seed);

    println!("Version: forza-painter-turbo v0.2.0");
    flush_stdout();

    let preloaded_resume = if let Some(ref resume_path) = args.resume_path {
        Some(load_resume_shapes(resume_path)?)
    } else {
        None
    };
    let forced_dims = preloaded_resume.as_ref().and_then(|resumed| {
        let bg = &resumed[0];
        if bg.shape_type == 1 && bg.data.len() >= 4 && bg.data[2] > 0 && bg.data[3] > 0 {
            Some((bg.data[2] as u32, bg.data[3] as u32))
        } else {
            None
        }
    });

    let allow_upscale = args.resume_path.is_none() && !args.render_only;
    let loaded_img =
        load_target_image_with_dims(&args.image_path, settings.max_resolution, allow_upscale, forced_dims)?;
    let engine = GpuEngine::new(loaded_img.width, loaded_img.height)?;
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
        _ => 1,
    };

    let effective_batch_k = args.batch_k.unwrap_or(settings.batch_k).min(16);
    let effective_perceptual_weight = args
        .perceptual_weight
        .unwrap_or(settings.perceptual_weight)
        .clamp(0.0, 2.0);

    println!(
        "Settings: stopAt={} randomSamples={} mutatedSamples={} batchK={} shapeMode={} perceptualWeight={:.2}",
        settings.stop_at,
        settings.random_samples,
        settings.mutated_samples,
        effective_batch_k,
        effective_shape_mode,
        effective_perceptual_weight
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
            data: vec![0, 0, loaded_img.width as i32, loaded_img.height as i32],
            color: bg,
            score: 0.0,
        });
        bg
    };

    let program = engine.build_program()?;
    let session = engine.init_session(
        &program,
        &loaded_img,
        bg_color,
        settings.error_grid_size,
        effective_perceptual_weight,
    )?;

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
        println!("FINISHED");
        flush_stdout();
        return Ok(());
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

    let mut cur_layer = (shapes.len().saturating_sub(1)) as u32;
    let stop_at = settings.stop_at;
    let policy = BatchPolicy::default();
    let mut saved_checkpoints: HashSet<u32> = HashSet::new();
    let mut cull_stage = 0u8;
    let mut last_preview_write: Option<Instant> = None;
    let mut last_preview_layer: Option<u32> = None;

    if cur_layer < stop_at && args.importance_ratio > 0.0 {
        session.update_error_grid_and_cdf(None)?;
    }

    let mut consecutive_misses = 0u32;
    let mut rect_ema: f32 = 0.40;
    while cur_layer < stop_at {
        // Optional lossless occlusion culling on fresh (non-resumed) runs to recycle
        // completely covered early layers back into detail layers.
        if !is_resumed && stop_at >= 200 {
            let trigger = (cull_stage == 0 && cur_layer >= (stop_at * 60) / 100)
                || (cull_stage == 1 && cur_layer >= (stop_at * 88) / 100);
            if trigger {
                cull_stage += 1;
                let gpu_drawables: Vec<GpuShape> = shapes[1..]
                    .iter()
                    .filter_map(|s| {
                        shape_record_to_gpu(s, loaded_img.width as i32, loaded_img.height as i32)
                    })
                    .collect();
                if gpu_drawables.len() == shapes.len() - 1 && !gpu_drawables.is_empty() {
                    let vis = session.find_visible_shape_flags(&gpu_drawables)?;
                    let mut kept_records = Vec::with_capacity(shapes.len());
                    let mut kept_gpu = Vec::with_capacity(gpu_drawables.len());
                    kept_records.push(shapes[0].clone());
                    for (idx, is_vis) in vis.iter().enumerate() {
                        if *is_vis {
                            kept_records.push(shapes[idx + 1].clone());
                            kept_gpu.push(gpu_drawables[idx]);
                        }
                    }
                    let culled = shapes.len() - kept_records.len();
                    if culled > 0 {
                        shapes = kept_records;
                        cur_layer = (shapes.len() - 1) as u32;
                        session.reset_canvas_and_rasterize(bg_color, &kept_gpu)?;
                        if args.importance_ratio > 0.0 {
                            session.update_error_grid_and_cdf(None)?;
                        }
                        println!(
                            "[{}/{}] Recycled {} fully occluded layer(s)",
                            cur_layer, stop_at, culled
                        );
                        flush_stdout();
                    }
                }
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

        let progress = if stop_at > 0 {
            (cur_layer as f32 / stop_at as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let phase_prior = if progress < 0.25 {
            0.40
        } else if progress < 0.75 {
            0.30
        } else {
            0.20
        };
        let rect_prob = match shape_mode_i32 {
            0 => 0.0,
            2 | 3 | 4 => 1.0,
            _ => (0.75 * rect_ema + 0.25 * phase_prior).clamp(0.15, 0.80),
        };

        let attempt_seed = seed
            .wrapping_add((consecutive_misses as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            .wrapping_add((cull_stage as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
        let mut candidates = session.evaluate_candidates(
            sample_count,
            cur_layer,
            stop_at,
            args.importance_ratio,
            settings.force_opaque_shapes,
            settings.posterize_levels,
            attempt_seed,
            shape_mode_i32,
            rect_prob,
        )?;

        candidates.retain(|s| s.a > 0 && s.delta.is_finite() && s.delta < 0.0);
        candidates.sort_by(|a, b| a.delta.partial_cmp(&b.delta).unwrap_or(std::cmp::Ordering::Equal));
        let exact_cap = if limit_k == 1 { 32 } else { 96 };
        if candidates.len() > exact_cap {
            candidates.truncate(exact_cap);
        }
        session.eval_exact_batch(
            &mut candidates,
            settings.force_opaque_shapes,
            settings.posterize_levels,
            shape_mode_i32,
        )?;

        let mut picked = select_disjoint_batch(
            &candidates,
            limit_k,
            loaded_img.width,
            loaded_img.height,
            policy,
        );
        if picked.is_empty() {
            consecutive_misses += 1;
            if consecutive_misses >= 8 {
                break;
            }
            continue;
        }

        if settings.mutated_samples > 0 {
            session.hill_climb_batch(
                &mut picked,
                settings.mutated_samples,
                settings.force_opaque_shapes,
                settings.posterize_levels,
                attempt_seed,
                cur_layer,
                shape_mode_i32,
            )?;
        }

        picked.retain(|s| s.a > 0 && s.delta.is_finite() && s.delta < 0.0);
        if picked.is_empty() {
            consecutive_misses += 1;
            if consecutive_misses >= 8 {
                break;
            }
            continue;
        }
        consecutive_misses = 0;

        if shape_mode_i32 == 1 {
            let non_ellipse_count = picked.iter().filter(|s| s.shape_type != 16).count();
            let rect_frac = (non_ellipse_count as f32) / (picked.len() as f32);
            rect_ema = 0.85 * rect_ema + 0.15 * rect_frac;
        }

        session.rasterize_shapes(&picked)?;
        if args.importance_ratio > 0.0 && cur_layer + (picked.len() as u32) < stop_at {
            session.update_error_grid_and_cdf(Some(&picked))?;
        }

        let mut need_preview = false;
        for sh in &picked {
            cur_layer += 1;
            shapes.push(gpu_shape_to_record(sh));
            let label = match sh.shape_type {
                2 => "rotated rectangle",
                4 => "rotated triangle",
                32 => "half circle",
                _ => "rotated ellipse",
            };
            println!(
                "[{}/{}] Added {} #{} (delta {:.6})",
                cur_layer, stop_at, label, cur_layer, sh.delta
            );
            if settings.save_at.contains(&cur_layer) && !saved_checkpoints.contains(&cur_layer) {
                saved_checkpoints.insert(cur_layer);
                let ckpt_path =
                    PathBuf::from(format!("{}.{}.json", out_prefix.display(), cur_layer));
                save_geometry_atomic(&ckpt_path, &shapes)?;
                println!(
                    "[{}/{}] Saved geometry checkpoint: {}",
                    cur_layer,
                    stop_at,
                    ckpt_path.display()
                );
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
                    let (pw, ph, rgba) =
                        session.read_preview_rgba(settings.max_preview_size, has_transparency)?;
                    worker.submit(rgba, pw, ph, cur_layer, stop_at);
                    last_preview_write = Some(Instant::now());
                    last_preview_layer = Some(cur_layer);
                }
            }
        }
        flush_stdout();
    }

    let final_json = PathBuf::from(format!("{}.json", out_prefix.display()));
    save_geometry_atomic(&final_json, &shapes)?;

    if let Some(ref mut worker) = preview_worker {
        if last_preview_layer != Some(cur_layer) {
            let (pw, ph, rgba) =
                session.read_preview_rgba(settings.max_preview_size, has_transparency)?;
            worker.submit(rgba, pw, ph, cur_layer, stop_at);
        }
        worker.finish();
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
