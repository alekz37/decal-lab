use crate::batch_select::adaptive_pad;
use crate::image_io::{compute_outside_distance_field, LoadedImage};
use crate::json_io::ShapeRecord;
use crate::cuda_ffi::CudaContext;
use crate::gpu_backend::{BackendKind, GpuBuffer, GpuContext, GpuEvent, GpuKernel, GpuProgram};
use crate::opencl_ffi::ClContext;
use std::cell::{Cell, RefCell};

pub const NUM_PRIMS: usize = 10;

#[repr(C, align(16))]
#[derive(Debug, Clone, Copy, Default)]
pub struct GpuShape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rot_deg: f32,
    pub shape_type: i32,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
    pub delta: f32,
    pub bx0: i32,
    pub by0: i32,
    pub bx1: i32,
    pub by1: i32,
    pub skew: f32,
    pub _pad0: i32,
    pub _pad1: i32,
    pub _pad2: i32,
}

const _: () = assert!(std::mem::size_of::<GpuShape>() == 64);

#[allow(dead_code)]
pub const EVAL_WG_SIZE: usize = 64;
pub const CDF_WG_SIZE: usize = 256;
pub const REDUCE_CHUNK: usize = 64;
pub const MAX_CANDIDATES_PER_STEP: usize = 262_144;
pub const MAX_HC_MUTANTS_PER_SEED: usize = 256;

pub fn prim_index(stype: i32) -> usize {
    match stype {
        16 => 0,
        2 => 1,
        4 => 2,
        32 => 3,
        64 => 4,
        65 => 5,
        66 => 6,
        67 => 7,
        68 => 8,
        69 => 9,
        _ => 0,
    }
}

pub fn supports_skew(stype: i32) -> bool {
    stype != 1 && stype != 16 && stype != 68
}

pub fn compute_ellipse_bbox(
    cx: i32,
    cy: i32,
    w: i32,
    h: i32,
    rot_deg: i32,
    img_w: i32,
    img_h: i32,
) -> (i32, i32, i32, i32) {
    let theta = (rot_deg as f32).to_radians();
    let s = theta.sin();
    let c = theta.cos();
    let fw = (w.max(1)) as f32;
    let fh = (h.max(1)) as f32;
    let hx = (fw * fw * c * c + fh * fh * s * s).sqrt().ceil() as i32 + 1;
    let hy = (fw * fw * s * s + fh * fh * c * c).sqrt().ceil() as i32 + 1;
    (
        (cx - hx).max(0),
        (cy - hy).max(0),
        (cx + hx).min(img_w - 1),
        (cy + hy).min(img_h - 1),
    )
}

pub fn compute_sheared_box_bbox(
    cx: i32,
    cy: i32,
    hw: i32,
    hh: i32,
    rot_deg: i32,
    skew: f32,
    img_w: i32,
    img_h: i32,
) -> (i32, i32, i32, i32) {
    let theta = (rot_deg as f32).to_radians();
    let s = theta.sin();
    let c = theta.cos();
    let fw = (hw.max(1)) as f32;
    let fh = (hh.max(1)) as f32;
    let sh = skew.abs() * fh;
    let ex0 = ((fw + sh) * c - fh * s).abs();
    let ex1 = ((fw + sh) * c + fh * s).abs();
    let ey0 = ((fw + sh) * s + fh * c).abs();
    let ey1 = ((fw + sh) * s - fh * c).abs();
    let hx = ex0.max(ex1).ceil() as i32 + 1;
    let hy = ey0.max(ey1).ceil() as i32 + 1;
    (
        (cx - hx).max(0),
        (cy - hy).max(0),
        (cx + hx).min(img_w - 1),
        (cy + hy).min(img_h - 1),
    )
}

pub fn shape_record_to_gpu(rec: &ShapeRecord, img_w: i32, img_h: i32) -> Option<GpuShape> {
    if rec.shape_type == 1 && rec.data.len() >= 4 {
        let x = rec.data[0].round() as i32;
        let y = rec.data[1].round() as i32;
        let w = (rec.data[2].round() as i32).max(0);
        let h = (rec.data[3].round() as i32).max(0);
        let bx0 = (x - (w + 1) / 2).max(0);
        let by0 = (y - (h + 1) / 2).max(0);
        let bx1 = (x + (w + 1) / 2).min(img_w - 1);
        let by1 = (y + (h + 1) / 2).min(img_h - 1);
        Some(GpuShape {
            x: x as f32,
            y: y as f32,
            w: w as f32,
            h: h as f32,
            rot_deg: 0.0,
            shape_type: 1,
            r: rec.color[0],
            g: rec.color[1],
            b: rec.color[2],
            a: rec.color[3],
            delta: rec.score as f32,
            bx0,
            by0,
            bx1,
            by1,
            skew: 0.0,
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
        })
    } else if rec.shape_type == 16 && rec.data.len() >= 5 {
        let x = rec.data[0].round() as i32;
        let y = rec.data[1].round() as i32;
        let w = (rec.data[2].round() as i32).max(1);
        let h = (rec.data[3].round() as i32).max(1);
        let rot = (rec.data[4].round() as i32).rem_euclid(360);
        let (bx0, by0, bx1, by1) = compute_ellipse_bbox(x, y, w, h, rot, img_w, img_h);
        Some(GpuShape {
            x: x as f32,
            y: y as f32,
            w: w as f32,
            h: h as f32,
            rot_deg: rot as f32,
            shape_type: 16,
            r: rec.color[0],
            g: rec.color[1],
            b: rec.color[2],
            a: rec.color[3],
            delta: rec.score as f32,
            bx0,
            by0,
            bx1,
            by1,
            skew: 0.0,
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
        })
    } else if matches!(rec.shape_type, 2 | 4 | 32 | 64 | 65 | 66 | 67 | 68 | 69)
        && rec.data.len() >= 5
    {
        let stype = rec.shape_type as i32;
        let x = rec.data[0].round() as i32;
        let y = rec.data[1].round() as i32;
        let hw = (((rec.data[2].round() as i32).max(1) + 1) / 2).max(1);
        let hh = (((rec.data[3].round() as i32).max(1) + 1) / 2).max(1);
        let rot = (rec.data[4].round() as i32).rem_euclid(360);
        let raw_skew = rec.data.get(5).copied().unwrap_or(0.0) as f32;
        let skew = if supports_skew(stype) && raw_skew.is_finite() {
            raw_skew.clamp(-0.85, 0.85)
        } else {
            0.0
        };
        let (bx0, by0, bx1, by1) =
            compute_sheared_box_bbox(x, y, hw, hh, rot, skew, img_w, img_h);
        Some(GpuShape {
            x: x as f32,
            y: y as f32,
            w: hw as f32,
            h: hh as f32,
            rot_deg: rot as f32,
            shape_type: stype,
            r: rec.color[0],
            g: rec.color[1],
            b: rec.color[2],
            a: rec.color[3],
            delta: rec.score as f32,
            bx0,
            by0,
            bx1,
            by1,
            skew,
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
        })
    } else {
        None
    }
}

pub fn gpu_shape_to_record(s: &GpuShape) -> ShapeRecord {
    let norm_rot = (s.rot_deg as f64).rem_euclid(360.0);
    if s.shape_type == 1 {
        ShapeRecord {
            shape_type: 1,
            data: vec![s.x as f64, s.y as f64, s.w as f64, s.h as f64],
            color: [s.r, s.g, s.b, s.a],
            score: s.delta as f64,
        }
    } else if s.shape_type == 16 {
        ShapeRecord {
            shape_type: 16,
            data: vec![
                s.x as f64,
                s.y as f64,
                (s.w as f64).max(1.0),
                (s.h as f64).max(1.0),
                norm_rot,
            ],
            color: [s.r, s.g, s.b, s.a],
            score: s.delta as f64,
        }
    } else {
        let mut data = vec![
            s.x as f64,
            s.y as f64,
            ((s.w as f64).max(1.0) * 2.0),
            ((s.h as f64).max(1.0) * 2.0),
            norm_rot,
        ];
        if supports_skew(s.shape_type) && s.skew.abs() >= 0.005 {
            let rounded_skew = ((s.skew as f64) * 1000.0).round() / 1000.0;
            data.push(rounded_skew);
        }
        ShapeRecord {
            shape_type: s.shape_type as u8,
            data,
            color: [s.r, s.g, s.b, s.a],
            score: s.delta as f64,
        }
    }
}

fn build_shape_precomp(shapes: &[GpuShape]) -> Vec<[f32; 4]> {
    let mut out = Vec::with_capacity(shapes.len());
    for sh in shapes {
        let theta = sh.rot_deg.to_radians();
        let sn = theta.sin();
        let cs = theta.cos();
        let fw = sh.w.max(1.0);
        let fh = sh.h.max(1.0);
        if sh.shape_type == 16 {
            out.push([sn, cs, 1.0 / (fw * fw), 1.0 / (fh * fh)]);
        } else {
            out.push([sn, cs, 1.0 / fw, 1.0 / fh]);
        }
    }
    out
}

fn select_red_wg_size(max_wg: usize) -> usize {
    let cap = max_wg.clamp(32, 256);
    let mut wg = 32usize;
    while wg * 2 <= cap {
        wg *= 2;
    }
    wg
}

fn round_down_pow2_wg(val: usize) -> usize {
    let cap = val.max(32);
    let mut wg = 32usize;
    while wg * 2 <= cap {
        wg *= 2;
    }
    wg
}

fn select_wg_2d(max_wg: usize) -> [usize; 2] {
    if max_wg >= 256 {
        [16, 16]
    } else if max_wg >= 128 {
        [16, 8]
    } else if max_wg >= 64 {
        [8, 8]
    } else {
        [8, 4]
    }
}

pub struct GpuEngine {
    pub ctx: GpuContext,
    pub eval_wg_size: usize,
    pub eval_warps_per_block: usize,
    pub hc_wg_size: usize,
    pub red_wg_size: usize,
    pub wg_2d: [usize; 2],
    pub use_subgroups: bool,
    pub use_nv_opts: bool,
    pub compute_units: u32,
    program_src: String,
    cuda_program_src: String,
}

impl GpuEngine {
    pub fn new(requested_backend: &str) -> Result<Self, String> {
        let ctx = match requested_backend {
            "cuda" => match CudaContext::create_best_gpu() {
                Ok(cuda_ctx) => GpuContext::Cuda(cuda_ctx),
                Err(err) if err.contains("nvrtc64_") => {
                    println!(
                        "CUDA requested, but NVRTC is missing ({err}); falling back to OpenCL."
                    );
                    GpuContext::OpenCl(ClContext::create_best_gpu()?)
                }
                Err(err) => return Err(err),
            },
            "opencl" => GpuContext::OpenCl(ClContext::create_best_gpu()?),
            "auto" => match CudaContext::create_best_gpu() {
                Ok(cuda_ctx) => GpuContext::Cuda(cuda_ctx),
                Err(err) => {
                    println!("CUDA unavailable ({err}); falling back to OpenCL.");
                    GpuContext::OpenCl(ClContext::create_best_gpu()?)
                }
            },
            other => {
                return Err(format!(
                    "unsupported backend '{other}'; decal-lab-engine supports 'auto', 'opencl', 'cuda'"
                ))
            }
        };

        let dev = ctx.device_info();
        let max_wg = if dev.max_work_group_size == 0 {
            64
        } else {
            dev.max_work_group_size
        };
        if dev.max_work_group_size > 0 && dev.max_work_group_size < 32 {
            return Err(format!(
                "GPU device \"{}\" max work-group size ({}) is below required 32.",
                dev.name, dev.max_work_group_size
            ));
        }

        let (eval_wg_size, eval_warps_per_block, hc_wg_size, red_wg_size, wg_2d, use_subgroups, use_nv_opts) =
            match ctx.kind() {
                BackendKind::Cuda => {
                    let (cc_maj, cc_min) = dev.compute_cap.unwrap_or((0, 0));
                    let eval_wg = 32usize;
                    let eval_warps = (max_wg / 32).clamp(1, 4);
                    let hc_wg = round_down_pow2_wg(256usize.min(max_wg));
                    let red_wg = select_red_wg_size(max_wg);
                    let wg2 = select_wg_2d(max_wg);
                    println!(
                        "CUDA: Selected device \"{}\" (Compute: sm_{}{}, VRAM: {}MB, SMs: {})",
                        dev.name, cc_maj, cc_min, dev.vram_mb, dev.compute_units
                    );
                    println!(
                        "CUDA Optimizations: wg={}x{}/{}, warp_shuffle=on, ldg=on, half4_mip0=on, cand_cache=on, nvrtc={}",
                        eval_wg,
                        eval_warps,
                        hc_wg,
                        dev.nvrtc_path.as_deref().unwrap_or("unknown")
                    );
                    println!("Backend: CUDA");
                    (eval_wg, eval_warps, hc_wg, red_wg, wg2, true, false)
                }
                BackendKind::OpenCl => {
                    let vendor_lc = dev.vendor.to_ascii_lowercase();
                    let is_nvidia = vendor_lc.contains("nvidia");
                    let is_intel = vendor_lc.contains("intel");
                    let has_khr_subgroups = dev
                        .extensions
                        .split_whitespace()
                        .any(|e| e == "cl_khr_subgroups");
                    let has_intel_reqd_sg = dev
                        .extensions
                        .split_whitespace()
                        .any(|e| e == "cl_intel_required_subgroup_size");
                    let has_nv_opts = dev
                        .extensions
                        .split_whitespace()
                        .any(|e| e == "cl_nv_compiler_options");
                    let use_sg = is_intel && has_khr_subgroups && has_intel_reqd_sg;
                    let use_nv = is_nvidia && has_nv_opts;
                    let eval_wg = if is_nvidia || use_sg {
                        32
                    } else {
                        round_down_pow2_wg(64usize.min(max_wg))
                    };
                    let eval_warps = 1usize;
                    let hc_wg = if is_nvidia {
                        round_down_pow2_wg(256usize.min(max_wg))
                    } else {
                        round_down_pow2_wg(64usize.min(max_wg))
                    };
                    let red_wg = select_red_wg_size(max_wg);
                    let wg2 = select_wg_2d(max_wg);
                    println!(
                        "OpenCL: Selected device \"{}\" (Vendor: \"{}\", GPU: {}, Discrete: {}, VRAM: {}MB, Compute Units: {})",
                        dev.name,
                        dev.vendor,
                        dev.is_gpu,
                        dev.is_discrete,
                        dev.vram_mb,
                        dev.compute_units
                    );
                    println!(
                        "OpenCL Optimizations: wg={}/{}, subgroups={}, mip1_mip2_l2=on, half4_mip0=on, cand_cache=on, nv_opt={}",
                        eval_wg,
                        hc_wg,
                        if use_sg { "on" } else { "off" },
                        if use_nv { "on" } else { "off" }
                    );
                    println!("Backend: OpenCL");
                    (eval_wg, eval_warps, hc_wg, red_wg, wg2, use_sg, use_nv)
                }
            };

        let mut program_src = String::new();
        program_src.push_str(include_str!("../kernels/common.cl"));
        program_src.push('\n');
        program_src.push_str(include_str!("../kernels/eval_candidates.cl"));
        program_src.push('\n');
        program_src.push_str(include_str!("../kernels/hill_climb.cl"));
        program_src.push('\n');
        program_src.push_str(include_str!("../kernels/error_grid.cl"));
        program_src.push('\n');
        program_src.push_str(include_str!("../kernels/rasterize.cl"));

        let mut cuda_program_src = String::new();
        cuda_program_src.push_str(include_str!("../kernels/cuda_compat.cuh"));
        cuda_program_src.push('\n');
        cuda_program_src.push_str(&program_src);

        Ok(Self {
            ctx,
            eval_wg_size,
            eval_warps_per_block,
            hc_wg_size,
            red_wg_size,
            wg_2d,
            use_subgroups,
            use_nv_opts,
            compute_units: dev.compute_units,
            program_src,
            cuda_program_src,
        })
    }

    pub fn build_program(&self) -> Result<GpuProgram<'_>, String> {
        match self.ctx.kind() {
            BackendKind::OpenCl => {
                let mut opts = format!(
                    "-DEVAL_WG_SIZE={} -DHC_WG_SIZE={} -DRED_WG_SIZE={}",
                    self.eval_wg_size, self.hc_wg_size, self.red_wg_size
                );
                if self.use_subgroups {
                    opts.push_str(" -DUSE_SUBGROUPS=1 -DUSE_INTEL_REQD_SG=1");
                }
                if self.use_nv_opts {
                    opts.push_str(" -cl-nv-opt-level=3");
                }
                self.ctx.build_opencl(&self.program_src, &opts)
            }
            BackendKind::Cuda => {
                let opts = vec![
                    format!("-DEVAL_WG_SIZE={}", self.eval_wg_size),
                    format!("-DHC_WG_SIZE={}", self.hc_wg_size),
                    format!("-DRED_WG_SIZE={}", self.red_wg_size),
                ];
                self.ctx.build_cuda(&self.cuda_program_src, &opts)
            }
        }
    }

    pub fn init_session<'a>(
        &'a self,
        prog: &'a GpuProgram<'a>,
        img: &LoadedImage,
        bg_color: [u8; 4],
        grid_size: u32,
        initial_perceptual_weight: f32,
        subject_mask: Option<&[f32]>,
        fg_weight: f32,
        bg_weight: f32,
        initial_stage_alpha: f32,
    ) -> Result<GpuSession<'a>, String> {
        let total_pixels = (img.width as usize) * (img.height as usize);
        let has_subject_mask = subject_mask.is_some();
        let d_subject_mask = if let Some(mask) = subject_mask {
            if mask.len() != total_pixels {
                return Err(format!(
                    "subject mask pixel count {} does not match image pixels {}",
                    mask.len(),
                    total_pixels
                ));
            }
            self.ctx.alloc_ro_copy(mask)?
        } else {
            self.ctx.alloc_ro_copy(&[1.0f32])?
        };
        let has_subject_i32 = if has_subject_mask { 1i32 } else { 0i32 };
        let d_target_rgba = self.ctx.alloc_ro_copy(&img.rgba)?;
        let d_target_lab = self.ctx.alloc_rw(total_pixels * 16)?;
        let d_target_alpha = self.ctx.alloc_rw(total_pixels)?;
        let trans_dist = compute_outside_distance_field(
            &img.rgba,
            img.width,
            img.height,
            img.has_transparency,
        );
        let d_trans_dist = self.ctx.alloc_ro_copy(&trans_dist)?;
        let d_canvas_rgb = self.ctx.alloc_rw(total_pixels * 16)?;
        let d_canvas_lab = self.ctx.alloc_rw(total_pixels * 16)?;
        let d_target_lab_h = self.ctx.alloc_rw(total_pixels * 8)?;
        let d_canvas_lab_h = self.ctx.alloc_rw(total_pixels * 8)?;
        let mip1_w = if img.width >= 512 && img.height >= 512 {
            (img.width + 1) / 2
        } else {
            0
        };
        let mip1_h = if mip1_w > 0 { (img.height + 1) / 2 } else { 0 };
        let mip1_bytes = ((mip1_w as usize) * (mip1_h as usize)).max(1) * 8;
        let d_target_lab_mip1 = self.ctx.alloc_rw(mip1_bytes)?;
        let d_canvas_lab_mip1 = self.ctx.alloc_rw(mip1_bytes)?;
        let mip_w = if img.width >= 512 && img.height >= 512 {
            (img.width + 3) / 4
        } else {
            0
        };
        let mip_h = if mip_w > 0 { (img.height + 3) / 4 } else { 0 };
        let mip_bytes = ((mip_w as usize) * (mip_h as usize)).max(1) * 8;
        let d_target_lab_mip2 = self.ctx.alloc_rw(mip_bytes)?;
        let d_canvas_lab_mip2 = self.ctx.alloc_rw(mip_bytes)?;
        let d_struct_tensor = self.ctx.alloc_rw(total_pixels * 16)?;
        let d_saliency = self.ctx.alloc_rw(total_pixels * 4)?;
        let d_preview_rgba = self.ctx.alloc_rw(total_pixels * 4)?;

        let init_cdf = [0.1f32; 2 * NUM_PRIMS];
        let d_prim_cdf = self.ctx.alloc_ro_copy(&init_cdf)?;

        let grid_cells = (grid_size as usize) * (grid_size as usize);
        let d_error_grid = self.ctx.alloc_rw(grid_cells * 4)?;
        let d_error_cdf = self.ctx.alloc_rw(grid_cells * 4)?;
        let d_dirty_boxes = self.ctx.alloc_rw(64 * 4 * 4)?;

        let max_cands = MAX_CANDIDATES_PER_STEP;
        let max_reduced = ((max_cands + REDUCE_CHUNK - 1) / REDUCE_CHUNK) * 2;
        let d_candidates = self.ctx.alloc_rw(max_cands * std::mem::size_of::<GpuShape>())?;
        let d_reduced = self.ctx.alloc_rw(max_reduced * std::mem::size_of::<GpuShape>())?;
        let d_hc_seeds = self.ctx.alloc_rw(128 * std::mem::size_of::<GpuShape>())?;
        let d_hc_mutants = self
            .ctx
            .alloc_rw(128 * MAX_HC_MUTANTS_PER_SEED * std::mem::size_of::<GpuShape>())?;
        let d_hc_orig_boxes = self.ctx.alloc_rw(128 * 4 * 4)?;
        let d_rast_shapes = self.ctx.alloc_rw(64 * std::mem::size_of::<GpuShape>())?;
        let d_scatter_shapes = self.ctx.alloc_rw(128 * std::mem::size_of::<GpuShape>())?;

        let k_init = prog.kernel("init_target_and_canvas")?;
        let total_i32 = total_pixels as i32;
        let bg_r = bg_color[0] as f32;
        let bg_g = bg_color[1] as f32;
        let bg_b = bg_color[2] as f32;
        let bg_a = bg_color[3] as f32;
        k_init.set_buf(0, &d_target_rgba)?;
        k_init.set_buf(1, &d_target_lab)?;
        k_init.set_buf(2, &d_target_alpha)?;
        k_init.set_buf(3, &d_canvas_rgb)?;
        k_init.set_buf(4, &d_canvas_lab)?;
        k_init.set_val(5, &total_i32)?;
        k_init.set_val(6, &bg_r)?;
        k_init.set_val(7, &bg_g)?;
        k_init.set_val(8, &bg_b)?;
        k_init.set_val(9, &bg_a)?;
        k_init.dispatch_1d(total_pixels, None)?;

        let k_grad = prog.kernel("compute_target_gradients")?;
        let w_i = img.width as i32;
        let h_i = img.height as i32;
        k_grad.set_buf(0, &d_target_lab)?;
        k_grad.set_buf(1, &d_target_alpha)?;
        k_grad.set_buf(2, &d_struct_tensor)?;
        k_grad.set_val(3, &w_i)?;
        k_grad.set_val(4, &h_i)?;
        let [lx, ly] = self.wg_2d;
        let gx = (((img.width as usize) + lx - 1) / lx) * lx;
        let gy = (((img.height as usize) + ly - 1) / ly) * ly;
        k_grad.dispatch_2d([gx, gy], Some([lx, ly]))?;

        let k_pweight = prog.kernel("compute_pixel_weights")?;
        k_pweight.set_buf(0, &d_target_lab)?;
        k_pweight.set_buf(1, &d_target_alpha)?;
        k_pweight.set_buf(2, &d_struct_tensor)?;
        k_pweight.set_buf(3, &d_trans_dist)?;
        k_pweight.set_buf(4, &d_saliency)?;
        k_pweight.set_val(5, &w_i)?;
        k_pweight.set_val(6, &h_i)?;
        k_pweight.set_val(7, &initial_perceptual_weight)?;
        k_pweight.set_buf(8, &d_subject_mask)?;
        k_pweight.set_val(9, &has_subject_i32)?;
        k_pweight.set_val(10, &fg_weight)?;
        k_pweight.set_val(11, &bg_weight)?;
        k_pweight.set_val(12, &initial_stage_alpha)?;
        k_pweight.dispatch_2d([gx, gy], Some([lx, ly]))?;

        let k_pw_reduce = prog.kernel("reduce_pixel_weight_sums")?;
        let k_pw_scale = prog.kernel("scale_pixel_weights")?;
        let k_update_pw = prog.kernel("update_perceptual_weights")?;
        let k_refresh_err = prog.kernel("refresh_canvas_errors")?;
        let k_pack_lab_h = prog.kernel("pack_lab_half_full")?;

        let session = GpuSession {
            engine: self,
            width: img.width,
            height: img.height,
            mip1_w,
            mip1_h,
            mip_w,
            mip_h,
            grid_size,
            cache_valid_len: Cell::new(0),
            cache_cursor: Cell::new(0),
            st_prim_cdf: RefCell::new(StagingSlot::with_capacity(2 * NUM_PRIMS)),
            st_rast_shapes: RefCell::new(StagingSlot::with_capacity(64)),
            st_scatter_shapes: RefCell::new(StagingSlot::with_capacity(128)),
            st_dirty_boxes: RefCell::new(StagingSlot::with_capacity(64 * 4)),
            st_hc_seeds: RefCell::new(StagingSlot::with_capacity(128)),
            st_hc_orig_boxes: RefCell::new(StagingSlot::with_capacity(128 * 4)),
            d_target_rgba,
            d_target_lab,
            d_target_alpha,
            d_canvas_rgb,
            d_canvas_lab,
            d_target_lab_h,
            d_canvas_lab_h,
            d_target_lab_mip1,
            d_canvas_lab_mip1,
            d_target_lab_mip2,
            d_canvas_lab_mip2,
            d_struct_tensor,
            d_saliency,
            d_subject_mask,
            has_subject_mask,
            d_prim_cdf,
            d_error_grid,
            d_error_cdf,
            d_dirty_boxes,
            d_candidates,
            d_reduced,
            d_hc_seeds,
            d_hc_mutants,
            d_hc_orig_boxes,
            d_rast_shapes,
            d_scatter_shapes,
            d_preview_rgba,
            k_eval: prog.kernel("generate_and_eval_candidates")?,
            k_scatter_exact: prog.kernel("scatter_exact_candidates")?,
            k_reduce: prog.kernel("reduce_best_per_chunk")?,
            k_hc: prog.kernel("hill_climb_step")?,
            k_hc_reduce: prog.kernel("reduce_hc_winners")?,
            k_err: prog.kernel("compute_error_grid_cells")?,
            k_cdf: prog.kernel("build_error_cdf")?,
            k_rast: prog.kernel("rasterize_shapes_region")?,
            k_reset: prog.kernel("reset_canvas_to_bg")?,
            k_vis: prog.kernel("compute_layer_visibility")?,
            k_top_owner: prog.kernel("compute_top_contributors_map")?,
            k_polish: prog.kernel("polish_layer_colors_pass")?,
            k_total_err: prog.kernel("reduce_total_canvas_error")?,
            k_rem_delta: prog.kernel("compute_layer_removal_deltas")?,
            k_update_pw,
            k_pw_reduce,
            k_pw_scale,
            k_refresh_err,
            k_pack_lab_h,
            k_mip1: prog.kernel("build_lab_mip1_region")?,
            k_mip2: prog.kernel("build_lab_mip2_region")?,
            k_preview: prog.kernel("downsample_canvas_preview")?,
        };

        if initial_perceptual_weight > 0.0 || has_subject_mask {
            session.normalize_pixel_weights()?;
        }
        session.pack_target_lab_half()?;
        session.refresh_errors()?;
        let mip1_w_i = mip1_w as i32;
        let mip1_h_i = mip1_h as i32;
        session.k_mip1.set_buf(0, &session.d_target_lab)?;
        session.k_mip1.set_buf(1, &session.d_canvas_lab)?;
        session.k_mip1.set_buf(2, &session.d_target_lab_mip1)?;
        session.k_mip1.set_buf(3, &session.d_canvas_lab_mip1)?;
        session.k_mip1.set_val(4, &w_i)?;
        session.k_mip1.set_val(5, &h_i)?;
        session.k_mip1.set_val(6, &mip1_w_i)?;
        session.k_mip1.set_val(7, &mip1_h_i)?;
        let mip_w_i = mip_w as i32;
        let mip_h_i = mip_h as i32;
        session.k_mip2.set_buf(0, &session.d_target_lab)?;
        session.k_mip2.set_buf(1, &session.d_canvas_lab)?;
        session.k_mip2.set_buf(2, &session.d_target_lab_mip2)?;
        session.k_mip2.set_buf(3, &session.d_canvas_lab_mip2)?;
        session.k_mip2.set_val(4, &w_i)?;
        session.k_mip2.set_val(5, &h_i)?;
        session.k_mip2.set_val(6, &mip_w_i)?;
        session.k_mip2.set_val(7, &mip_h_i)?;
        session.update_lab_mip2(None, true)?;
        self.ctx.finish()?;
        drop(d_trans_dist);

        // Pre-bind invariant buffer and image dimension arguments once per session.
        let g_i = grid_size as i32;
        let total_cells_i32 = (grid_size * grid_size) as i32;
        let has_trans_i32: i32 = if img.has_transparency { 1 } else { 0 };

        session.k_eval.set_buf(0, &session.d_target_lab)?;
        session.k_eval.set_buf(1, &session.d_canvas_lab)?;
        session.k_eval.set_buf(2, &session.d_error_cdf)?;
        session.k_eval.set_buf(3, &session.d_struct_tensor)?;
        session.k_eval.set_buf(4, &session.d_prim_cdf)?;
        session.k_eval.set_val(5, &g_i)?;
        session.k_eval.set_val(7, &w_i)?;
        session.k_eval.set_val(8, &h_i)?;
        session.k_eval.set_buf(16, &session.d_candidates)?;
        session.k_eval.set_val(20, &has_trans_i32)?;
        session.k_eval.set_buf(21, &session.d_target_lab_mip2)?;
        session.k_eval.set_buf(22, &session.d_canvas_lab_mip2)?;
        session.k_eval.set_val(23, &mip_w_i)?;
        session.k_eval.set_val(24, &mip_h_i)?;
        session.k_eval.set_buf(25, &session.d_target_lab_mip1)?;
        session.k_eval.set_buf(26, &session.d_canvas_lab_mip1)?;
        session.k_eval.set_val(27, &mip1_w_i)?;
        session.k_eval.set_val(28, &mip1_h_i)?;
        session.k_eval.set_buf(29, &session.d_target_lab_h)?;
        session.k_eval.set_buf(30, &session.d_canvas_lab_h)?;
        session.k_eval.set_buf(31, &session.d_dirty_boxes)?;

        session.k_scatter_exact.set_buf(0, &session.d_scatter_shapes)?;
        session.k_scatter_exact.set_buf(3, &session.d_candidates)?;

        session.k_reduce.set_buf(0, &session.d_candidates)?;
        session.k_reduce.set_buf(3, &session.d_reduced)?;

        session.k_hc.set_buf(0, &session.d_target_rgba)?;
        session.k_hc.set_buf(1, &session.d_target_lab)?;
        session.k_hc.set_buf(2, &session.d_canvas_rgb)?;
        session.k_hc.set_buf(3, &session.d_canvas_lab)?;
        session.k_hc.set_buf(4, &session.d_hc_seeds)?;
        session.k_hc.set_val(10, &w_i)?;
        session.k_hc.set_val(11, &h_i)?;
        session.k_hc.set_buf(15, &session.d_hc_mutants)?;
        session.k_hc.set_val(19, &has_trans_i32)?;

        session.k_hc_reduce.set_buf(0, &session.d_hc_mutants)?;
        session.k_hc_reduce.set_buf(1, &session.d_hc_seeds)?;
        session.k_hc_reduce.set_buf(2, &session.d_hc_orig_boxes)?;

        session.k_err.set_buf(0, &session.d_canvas_lab)?;
        session.k_err.set_buf(1, &session.d_error_grid)?;
        session.k_err.set_val(2, &g_i)?;
        session.k_err.set_val(3, &w_i)?;
        session.k_err.set_val(4, &h_i)?;
        session.k_err.set_buf(6, &session.d_dirty_boxes)?;

        session.k_cdf.set_buf(0, &session.d_error_grid)?;
        session.k_cdf.set_buf(1, &session.d_error_cdf)?;
        session.k_cdf.set_val(2, &total_cells_i32)?;

        session.k_rast.set_buf(0, &session.d_canvas_rgb)?;
        session.k_rast.set_buf(1, &session.d_canvas_lab)?;
        session.k_rast.set_buf(2, &session.d_target_lab)?;
        session.k_rast.set_buf(3, &session.d_rast_shapes)?;
        session.k_rast.set_val(5, &w_i)?;
        session.k_rast.set_buf(10, &session.d_canvas_lab_h)?;

        session.k_reset.set_buf(0, &session.d_canvas_rgb)?;
        session.k_reset.set_buf(1, &session.d_canvas_lab)?;
        session.k_reset.set_buf(2, &session.d_target_lab)?;
        session.k_reset.set_val(3, &total_i32)?;
        session.k_reset.set_buf(8, &session.d_canvas_lab_h)?;

        session.k_preview.set_buf(0, &session.d_canvas_rgb)?;
        session.k_preview.set_buf(1, &session.d_target_rgba)?;
        session.k_preview.set_val(2, &w_i)?;
        session.k_preview.set_val(3, &h_i)?;
        session.k_preview.set_buf(7, &session.d_preview_rgba)?;

        Ok(session)
    }
}

struct StagingSlot<'a, T> {
    // Declare `event` before `buf` and wait in Drop so host memory stays valid until DMA completes.
    event: Option<GpuEvent<'a>>,
    buf: Vec<T>,
}

impl<'a, T: Copy> StagingSlot<'a, T> {
    fn with_capacity(cap: usize) -> Self {
        Self {
            event: None,
            buf: Vec::with_capacity(cap),
        }
    }

    fn write(
        &mut self,
        ctx: &'a GpuContext,
        d_buf: &GpuBuffer<'a>,
        data: &[T],
    ) -> Result<(), String> {
        if let Some(ev) = self.event.take() {
            ev.wait()?;
        }
        self.buf.clear();
        self.buf.extend_from_slice(data);
        self.event = unsafe { ctx.write_slice_async(d_buf, 0, &self.buf)? };
        Ok(())
    }
}

impl<T> Drop for StagingSlot<'_, T> {
    fn drop(&mut self) {
        if let Some(ev) = self.event.take() {
            let _ = ev.wait();
        }
    }
}

pub struct PendingPreview<'a> {
    pw: u32,
    ph: u32,
    cur_layer: u32,
    stop_at: u32,
    // Declare `event` before `buf` and wait in Drop so `buf` outlives the async readback.
    event: Option<GpuEvent<'a>>,
    buf: Vec<u8>,
}

impl PendingPreview<'_> {
    pub fn is_ready(&self) -> bool {
        self.event.as_ref().map(|e| e.is_complete()).unwrap_or(true)
    }

    pub fn finish(mut self) -> Result<(u32, u32, Vec<u8>, u32, u32), String> {
        if let Some(ev) = self.event.take() {
            ev.wait()?;
        }
        let buf = std::mem::take(&mut self.buf);
        Ok((self.pw, self.ph, buf, self.cur_layer, self.stop_at))
    }
}

impl Drop for PendingPreview<'_> {
    fn drop(&mut self) {
        if let Some(ev) = self.event.take() {
            let _ = ev.wait();
        }
    }
}

pub struct GpuSession<'a> {
    engine: &'a GpuEngine,
    pub width: u32,
    pub height: u32,
    pub mip1_w: u32,
    pub mip1_h: u32,
    pub mip_w: u32,
    pub mip_h: u32,
    pub grid_size: u32,
    cache_valid_len: Cell<usize>,
    cache_cursor: Cell<usize>,
    st_prim_cdf: RefCell<StagingSlot<'a, f32>>,
    st_rast_shapes: RefCell<StagingSlot<'a, GpuShape>>,
    st_scatter_shapes: RefCell<StagingSlot<'a, GpuShape>>,
    st_dirty_boxes: RefCell<StagingSlot<'a, i32>>,
    st_hc_seeds: RefCell<StagingSlot<'a, GpuShape>>,
    st_hc_orig_boxes: RefCell<StagingSlot<'a, i32>>,
    #[allow(dead_code)]
    d_target_rgba: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_target_lab: GpuBuffer<'a>,
    d_target_alpha: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_canvas_rgb: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_canvas_lab: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_target_lab_h: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_canvas_lab_h: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_target_lab_mip1: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_canvas_lab_mip1: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_target_lab_mip2: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_canvas_lab_mip2: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_struct_tensor: GpuBuffer<'a>,
    d_saliency: GpuBuffer<'a>,
    d_subject_mask: GpuBuffer<'a>,
    has_subject_mask: bool,
    d_prim_cdf: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_error_grid: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_error_cdf: GpuBuffer<'a>,
    d_dirty_boxes: GpuBuffer<'a>,
    #[allow(dead_code)]
    d_candidates: GpuBuffer<'a>,
    d_reduced: GpuBuffer<'a>,
    d_hc_seeds: GpuBuffer<'a>,
    d_hc_mutants: GpuBuffer<'a>,
    d_hc_orig_boxes: GpuBuffer<'a>,
    d_rast_shapes: GpuBuffer<'a>,
    d_scatter_shapes: GpuBuffer<'a>,
    d_preview_rgba: GpuBuffer<'a>,
    k_eval: GpuKernel<'a>,
    k_scatter_exact: GpuKernel<'a>,
    k_reduce: GpuKernel<'a>,
    k_hc: GpuKernel<'a>,
    k_hc_reduce: GpuKernel<'a>,
    k_err: GpuKernel<'a>,
    k_cdf: GpuKernel<'a>,
    k_rast: GpuKernel<'a>,
    k_reset: GpuKernel<'a>,
    k_vis: GpuKernel<'a>,
    k_top_owner: GpuKernel<'a>,
    k_polish: GpuKernel<'a>,
    k_total_err: GpuKernel<'a>,
    k_rem_delta: GpuKernel<'a>,
    k_update_pw: GpuKernel<'a>,
    k_pw_reduce: GpuKernel<'a>,
    k_pw_scale: GpuKernel<'a>,
    k_refresh_err: GpuKernel<'a>,
    k_pack_lab_h: GpuKernel<'a>,
    k_mip1: GpuKernel<'a>,
    k_mip2: GpuKernel<'a>,
    k_preview: GpuKernel<'a>,
}

impl<'a> GpuSession<'a> {
    fn normalize_pixel_weights(&self) -> Result<(), String> {
        let total_pixels = (self.width as usize) * (self.height as usize);
        let total_i32 = total_pixels as i32;
        let num_groups = 256usize;
        let wg = self.engine.red_wg_size;
        let d_partial_sums = self.engine.ctx.alloc_rw(num_groups * 4)?;
        let d_partial_counts = self.engine.ctx.alloc_rw(num_groups * 4)?;
        self.k_pw_reduce.set_buf(0, &self.d_target_lab)?;
        self.k_pw_reduce.set_val(1, &total_i32)?;
        self.k_pw_reduce.set_buf(2, &d_partial_sums)?;
        self.k_pw_reduce.set_buf(3, &d_partial_counts)?;
        self.k_pw_reduce.dispatch_1d(num_groups * wg, Some(wg))?;

        let mut partial_sums = vec![0.0f32; num_groups];
        let mut partial_counts = vec![0.0f32; num_groups];
        self.engine.ctx.read_slice(&d_partial_sums, 0, &mut partial_sums)?;
        self.engine.ctx.read_slice(&d_partial_counts, 0, &mut partial_counts)?;
        let total_sum: f64 = partial_sums.iter().map(|&v| v as f64).sum();
        let total_count: f64 = partial_counts.iter().map(|&v| v as f64).sum();
        if total_sum > 1e-3 && total_count > 0.0 {
            let scale = (total_count / total_sum) as f32;
            if (scale - 1.0).abs() > 1e-5 {
                self.k_pw_scale.set_buf(0, &self.d_target_lab)?;
                self.k_pw_scale.set_val(1, &total_i32)?;
                self.k_pw_scale.set_val(2, &scale)?;
                self.k_pw_scale.dispatch_1d(total_pixels, None)?;
            }
        }
        Ok(())
    }

    pub fn invalidate_candidate_cache(&self) {
        self.cache_valid_len.set(0);
        self.cache_cursor.set(0);
    }

    fn pack_target_lab_half(&self) -> Result<(), String> {
        let total_pixels = (self.width as usize) * (self.height as usize);
        let total_i32 = total_pixels as i32;
        self.k_pack_lab_h.set_buf(0, &self.d_target_lab)?;
        self.k_pack_lab_h.set_buf(1, &self.d_target_lab_h)?;
        self.k_pack_lab_h.set_val(2, &total_i32)?;
        self.k_pack_lab_h.dispatch_1d(total_pixels, None)
    }

    fn refresh_errors(&self) -> Result<(), String> {
        let total_pixels = (self.width as usize) * (self.height as usize);
        let total_i32 = total_pixels as i32;
        self.k_refresh_err.set_buf(0, &self.d_target_lab)?;
        self.k_refresh_err.set_buf(1, &self.d_canvas_lab)?;
        self.k_refresh_err.set_val(2, &total_i32)?;
        self.k_refresh_err.set_buf(3, &self.d_canvas_lab_h)?;
        self.k_refresh_err.dispatch_1d(total_pixels, None)
    }

    pub fn update_perceptual_weight_stage(
        &self,
        stage_pw: f32,
        fg_weight: f32,
        bg_weight: f32,
        stage_alpha: f32,
    ) -> Result<(), String> {
        let total_pixels = (self.width as usize) * (self.height as usize);
        let total_i32 = total_pixels as i32;
        let has_subject_i32 = if self.has_subject_mask { 1i32 } else { 0i32 };
        self.k_update_pw.set_buf(0, &self.d_target_lab)?;
        self.k_update_pw.set_buf(1, &self.d_target_alpha)?;
        self.k_update_pw.set_buf(2, &self.d_saliency)?;
        self.k_update_pw.set_val(3, &total_i32)?;
        self.k_update_pw.set_val(4, &stage_pw)?;
        self.k_update_pw.set_buf(5, &self.d_subject_mask)?;
        self.k_update_pw.set_val(6, &has_subject_i32)?;
        self.k_update_pw.set_val(7, &fg_weight)?;
        self.k_update_pw.set_val(8, &bg_weight)?;
        self.k_update_pw.set_val(9, &stage_alpha)?;
        self.k_update_pw.dispatch_1d(total_pixels, None)?;
        if stage_pw > 0.0 || self.has_subject_mask {
            self.normalize_pixel_weights()?;
        }
        self.pack_target_lab_half()?;
        self.refresh_errors()?;
        self.update_lab_mip2(None, true)?;
        self.invalidate_candidate_cache();
        Ok(())
    }

    pub fn update_lab_mip2(
        &self,
        region: Option<(i32, i32, i32, i32)>,
        update_target: bool,
    ) -> Result<(), String> {
        let [lx, ly] = self.engine.wg_2d;
        let upd_t: i32 = if update_target { 1 } else { 0 };
        if self.mip1_w > 0 && self.mip1_h > 0 {
            let mw1 = self.mip1_w as i32;
            let mh1 = self.mip1_h as i32;
            let (mx0, my0, mx1, my1) = match region {
                Some((ux0, uy0, ux1, uy1)) => (
                    (ux0 >> 1).clamp(0, mw1 - 1),
                    (uy0 >> 1).clamp(0, mh1 - 1),
                    (ux1 >> 1).clamp(0, mw1 - 1),
                    (uy1 >> 1).clamp(0, mh1 - 1),
                ),
                None => (0, 0, mw1 - 1, mh1 - 1),
            };
            if mx0 <= mx1 && my0 <= my1 {
                let bw = (mx1 - mx0 + 1) as usize;
                let bh = (my1 - my0 + 1) as usize;
                let gx = ((bw + lx - 1) / lx) * lx;
                let gy = ((bh + ly - 1) / ly) * ly;
                self.k_mip1.set_val(8, &mx0)?;
                self.k_mip1.set_val(9, &my0)?;
                self.k_mip1.set_val(10, &mx1)?;
                self.k_mip1.set_val(11, &my1)?;
                self.k_mip1.set_val(12, &upd_t)?;
                self.k_mip1.dispatch_2d([gx, gy], Some([lx, ly]))?;
            }
        }
        if self.mip_w == 0 || self.mip_h == 0 {
            return Ok(());
        }
        let mw = self.mip_w as i32;
        let mh = self.mip_h as i32;
        let (mx0, my0, mx1, my1) = match region {
            Some((ux0, uy0, ux1, uy1)) => (
                (ux0 >> 2).clamp(0, mw - 1),
                (uy0 >> 2).clamp(0, mh - 1),
                (ux1 >> 2).clamp(0, mw - 1),
                (uy1 >> 2).clamp(0, mh - 1),
            ),
            None => (0, 0, mw - 1, mh - 1),
        };
        if mx0 > mx1 || my0 > my1 {
            return Ok(());
        }
        let bw = (mx1 - mx0 + 1) as usize;
        let bh = (my1 - my0 + 1) as usize;
        let gx = ((bw + lx - 1) / lx) * lx;
        let gy = ((bh + ly - 1) / ly) * ly;
        self.k_mip2.set_val(8, &mx0)?;
        self.k_mip2.set_val(9, &my0)?;
        self.k_mip2.set_val(10, &mx1)?;
        self.k_mip2.set_val(11, &my1)?;
        self.k_mip2.set_val(12, &upd_t)?;
        self.k_mip2.dispatch_2d([gx, gy], Some([lx, ly]))
    }

    pub fn update_prim_cdf(&self, cdf: &[f32; 2 * NUM_PRIMS]) -> Result<(), String> {
        self.st_prim_cdf
            .borrow_mut()
            .write(&self.engine.ctx, &self.d_prim_cdf, cdf)
    }

    pub fn rasterize_shapes(&self, shapes: &[GpuShape]) -> Result<(), String> {
        self.rasterize_shapes_inner(shapes, true)
    }

    fn rasterize_shapes_inner(&self, shapes: &[GpuShape], update_mip2: bool) -> Result<(), String> {
        if shapes.is_empty() {
            return Ok(());
        }
        let w = self.width as i32;
        let h = self.height as i32;
        let [lx, ly] = self.engine.wg_2d;
        let flush_every = shapes.len() > 256;
        let mut all_x0 = i32::MAX;
        let mut all_y0 = i32::MAX;
        let mut all_x1 = i32::MIN;
        let mut all_y1 = i32::MIN;

        for (chunk_idx, chunk) in shapes.chunks(64).enumerate() {
            let mut ux0 = i32::MAX;
            let mut uy0 = i32::MAX;
            let mut ux1 = i32::MIN;
            let mut uy1 = i32::MIN;
            for sh in chunk {
                if sh.a == 0 {
                    continue;
                }
                ux0 = ux0.min(sh.bx0);
                uy0 = uy0.min(sh.by0);
                ux1 = ux1.max(sh.bx1);
                uy1 = uy1.max(sh.by1);
            }
            ux0 = ux0.max(0);
            uy0 = uy0.max(0);
            ux1 = ux1.min(w - 1);
            uy1 = uy1.min(h - 1);
            if ux0 > ux1 || uy0 > uy1 {
                continue;
            }
            all_x0 = all_x0.min(ux0);
            all_y0 = all_y0.min(uy0);
            all_x1 = all_x1.max(ux1);
            all_y1 = all_y1.max(uy1);

            let bw = (ux1 - ux0 + 1) as usize;
            let bh = (uy1 - uy0 + 1) as usize;
            let gx = ((bw + lx - 1) / lx) * lx;
            let gy = ((bh + ly - 1) / ly) * ly;

            self.st_rast_shapes
                .borrow_mut()
                .write(&self.engine.ctx, &self.d_rast_shapes, chunk)?;
            let count = chunk.len() as i32;
            self.k_rast.set_val(4, &count)?;
            self.k_rast.set_val(6, &ux0)?;
            self.k_rast.set_val(7, &uy0)?;
            self.k_rast.set_val(8, &ux1)?;
            self.k_rast.set_val(9, &uy1)?;
            self.k_rast.dispatch_2d([gx, gy], Some([lx, ly]))?;
            if flush_every && (chunk_idx + 1) % 4 == 0 {
                self.engine.ctx.flush()?;
            }
        }
        if update_mip2 && all_x0 <= all_x1 && all_y0 <= all_y1 {
            self.update_lab_mip2(Some((all_x0, all_y0, all_x1, all_y1)), false)?;
        }
        Ok(())
    }

    pub fn reset_canvas_and_rasterize(
        &self,
        bg_color: [u8; 4],
        shapes: &[GpuShape],
    ) -> Result<(), String> {
        let total_pixels = (self.width as usize) * (self.height as usize);
        let bg_r = bg_color[0] as f32;
        let bg_g = bg_color[1] as f32;
        let bg_b = bg_color[2] as f32;
        let bg_a = bg_color[3] as f32;

        self.k_reset.set_val(4, &bg_r)?;
        self.k_reset.set_val(5, &bg_g)?;
        self.k_reset.set_val(6, &bg_b)?;
        self.k_reset.set_val(7, &bg_a)?;
        self.k_reset.dispatch_1d(total_pixels, None)?;

        self.invalidate_candidate_cache();
        self.rasterize_shapes_inner(shapes, false)?;
        self.update_lab_mip2(None, false)
    }

    fn dispatch_top_contributors_chunked(
        &self,
        d_shapes: &GpuBuffer<'_>,
        d_precomp: &GpuBuffer<'_>,
        count: i32,
        d_top_idx: &GpuBuffer<'_>,
        d_top_weight: &GpuBuffer<'_>,
    ) -> Result<(), String> {
        const ROW_STRIP: i32 = 128;
        let w = self.width as i32;
        let h = self.height as i32;
        self.k_top_owner.set_buf(0, &self.d_target_alpha)?;
        self.k_top_owner.set_buf(1, d_shapes)?;
        self.k_top_owner.set_buf(2, d_precomp)?;
        self.k_top_owner.set_val(3, &count)?;
        self.k_top_owner.set_buf(4, d_top_idx)?;
        self.k_top_owner.set_buf(5, d_top_weight)?;
        self.k_top_owner.set_val(6, &w)?;
        self.k_top_owner.set_val(7, &h)?;

        let [lx, ly] = self.engine.wg_2d;
        let gx = (((self.width as usize) + lx - 1) / lx) * lx;
        let mut y0 = 0i32;
        while y0 < h {
            let y1 = (y0 + ROW_STRIP).min(h);
            let strip_h = (y1 - y0) as usize;
            let gy = ((strip_h + ly - 1) / ly) * ly;
            self.k_top_owner.set_val(8, &y0)?;
            self.k_top_owner.set_val(9, &y1)?;
            self.k_top_owner.dispatch_2d([gx, gy], Some([lx, ly]))?;
            self.engine.ctx.flush()?;
            y0 = y1;
        }
        Ok(())
    }

    pub fn compute_layer_contributions(
        &self,
        shapes: &[GpuShape],
        step_px: i32,
    ) -> Result<Vec<(u32, u32)>, String> {
        if shapes.is_empty() {
            return Ok(Vec::new());
        }
        const ROW_STRIP: i32 = 128;
        let step = step_px.max(1);
        let precomp = build_shape_precomp(shapes);
        let d_shapes = self.engine.ctx.alloc_ro_copy(shapes)?;
        let d_precomp = self.engine.ctx.alloc_ro_copy(&precomp)?;
        let zeros = vec![0u32; shapes.len()];
        let d_contrib = self.engine.ctx.alloc_rw_copy(&zeros)?;
        let d_pixels = self.engine.ctx.alloc_rw_copy(&zeros)?;

        let count = shapes.len() as i32;
        let w = self.width as i32;
        let h = self.height as i32;
        self.k_vis.set_buf(0, &self.d_target_alpha)?;
        self.k_vis.set_buf(1, &d_shapes)?;
        self.k_vis.set_buf(2, &d_precomp)?;
        self.k_vis.set_val(3, &count)?;
        self.k_vis.set_buf(4, &d_contrib)?;
        self.k_vis.set_buf(5, &d_pixels)?;
        self.k_vis.set_val(6, &w)?;
        self.k_vis.set_val(7, &h)?;
        self.k_vis.set_val(8, &step)?;

        let sw = ((w + step - 1) / step) as usize;
        let [lx, ly] = self.engine.wg_2d;
        let gx = ((sw + lx - 1) / lx) * lx;
        let row_strip = ((ROW_STRIP + step - 1) / step) * step;
        let mut y0 = 0i32;
        while y0 < h {
            let y1 = (y0 + row_strip).min(h);
            let strip_sh = ((y1 - y0 + step - 1) / step) as usize;
            let gy = ((strip_sh + ly - 1) / ly) * ly;
            self.k_vis.set_val(9, &y0)?;
            self.k_vis.set_val(10, &y1)?;
            self.k_vis.dispatch_2d([gx, gy], Some([lx, ly]))?;
            self.engine.ctx.flush()?;
            y0 = y1;
        }

        let mut contrib = vec![0u32; shapes.len()];
        let mut pixels = vec![0u32; shapes.len()];
        self.engine.ctx.read_slice(&d_contrib, 0, &mut contrib)?;
        self.engine.ctx.read_slice(&d_pixels, 0, &mut pixels)?;
        Ok(contrib.into_iter().zip(pixels).collect())
    }

    pub fn compute_total_canvas_error(&self) -> Result<f64, String> {
        let total_pixels = (self.width as usize) * (self.height as usize);
        let total_i32 = total_pixels as i32;
        let num_groups = 256usize;
        let wg = self.engine.red_wg_size;
        let d_partial = self.engine.ctx.alloc_rw(num_groups * 4)?;
        self.k_total_err.set_buf(0, &self.d_target_lab)?;
        self.k_total_err.set_buf(1, &self.d_canvas_lab)?;
        self.k_total_err.set_val(2, &total_i32)?;
        self.k_total_err.set_buf(3, &d_partial)?;
        self.k_total_err.dispatch_1d(num_groups * wg, Some(wg))?;
        let mut partial = vec![0.0f32; num_groups];
        self.engine.ctx.read_slice(&d_partial, 0, &mut partial)?;
        Ok(partial.iter().map(|&v| v as f64).sum())
    }

    pub fn compute_layer_removal_deltas(
        &self,
        shapes: &[GpuShape],
        cand_indices: &[i32],
        expected_vis_px: &[u32],
    ) -> Result<Vec<f32>, String> {
        if cand_indices.is_empty() || shapes.is_empty() || shapes.len() >= 65535 {
            return Ok(vec![1e30f32; cand_indices.len()]);
        }
        let total_pixels = (self.width as usize) * (self.height as usize);
        let precomp = build_shape_precomp(shapes);
        let d_shapes = self.engine.ctx.alloc_ro_copy(shapes)?;
        let d_precomp = self.engine.ctx.alloc_ro_copy(&precomp)?;
        let d_top_idx = self.engine.ctx.alloc_rw(total_pixels * 8)?;
        let d_top_weight = self.engine.ctx.alloc_rw(total_pixels * 4)?;
        let d_cands = self.engine.ctx.alloc_ro_copy(cand_indices)?;
        let d_expected_vis = self.engine.ctx.alloc_ro_copy(expected_vis_px)?;
        let d_deltas = self.engine.ctx.alloc_rw(cand_indices.len() * 4)?;

        let count = shapes.len() as i32;
        let w = self.width as i32;
        let h = self.height as i32;
        self.dispatch_top_contributors_chunked(
            &d_shapes,
            &d_precomp,
            count,
            &d_top_idx,
            &d_top_weight,
        )?;

        let n_cands = cand_indices.len() as i32;
        let wg = self.engine.hc_wg_size;
        self.k_rem_delta.set_buf(0, &self.d_target_lab)?;
        self.k_rem_delta.set_buf(1, &self.d_canvas_rgb)?;
        self.k_rem_delta.set_buf(2, &self.d_canvas_lab)?;
        self.k_rem_delta.set_buf(3, &d_top_idx)?;
        self.k_rem_delta.set_buf(4, &d_top_weight)?;
        self.k_rem_delta.set_buf(5, &d_shapes)?;
        self.k_rem_delta.set_val(6, &count)?;
        self.k_rem_delta.set_buf(7, &d_cands)?;
        self.k_rem_delta.set_buf(8, &d_expected_vis)?;
        self.k_rem_delta.set_val(9, &n_cands)?;
        self.k_rem_delta.set_buf(10, &d_deltas)?;
        self.k_rem_delta.set_val(11, &w)?;
        self.k_rem_delta.set_val(12, &h)?;
        self.k_rem_delta.dispatch_1d(cand_indices.len() * wg, Some(wg))?;

        let mut deltas = vec![0.0f32; cand_indices.len()];
        self.engine.ctx.read_slice(&d_deltas, 0, &mut deltas)?;
        Ok(deltas)
    }

    pub fn post_polish_colors(
        &self,
        bg_color: [u8; 4],
        shapes: &mut [GpuShape],
        resume_prefix_drawables: usize,
        posterize_levels: u32,
    ) -> Result<usize, String> {
        if shapes.len() <= resume_prefix_drawables || shapes.len() >= 65535 {
            return Ok(0);
        }
        let total_pixels = (self.width as usize) * (self.height as usize);
        let err_0 = self.compute_total_canvas_error()?;
        let precomp = build_shape_precomp(shapes);
        let d_shapes = self.engine.ctx.alloc_rw_copy(shapes)?;
        let d_precomp = self.engine.ctx.alloc_ro_copy(&precomp)?;
        let d_top_idx = self.engine.ctx.alloc_rw(total_pixels * 8)?;
        let d_top_weight = self.engine.ctx.alloc_rw(total_pixels * 4)?;

        let count = shapes.len() as i32;
        let w = self.width as i32;
        let h = self.height as i32;
        self.dispatch_top_contributors_chunked(
            &d_shapes,
            &d_precomp,
            count,
            &d_top_idx,
            &d_top_weight,
        )?;

        let wg = self.engine.hc_wg_size;
        let post_i = posterize_levels as i32;
        self.k_polish.set_buf(0, &self.d_target_rgba)?;
        self.k_polish.set_buf(1, &self.d_target_lab)?;
        self.k_polish.set_buf(2, &self.d_canvas_rgb)?;
        self.k_polish.set_buf(3, &d_top_idx)?;
        self.k_polish.set_buf(4, &d_top_weight)?;
        self.k_polish.set_buf(5, &d_shapes)?;
        self.k_polish.set_val(7, &count)?;
        self.k_polish.set_val(8, &w)?;
        self.k_polish.set_val(9, &h)?;
        self.k_polish.set_val(10, &post_i)?;

        let mut committed = shapes.to_vec();
        let mut best_err = err_0;
        let mut updated = vec![GpuShape::default(); shapes.len()];

        for &semi_damp in &[0.85f32, 0.65f32, 0.50f32, 0.35f32] {
            self.k_polish.set_val(11, &semi_damp)?;
            let mut offset = resume_prefix_drawables;
            while offset < committed.len() {
                let batch = (committed.len() - offset).min(128);
                let off_i = offset as i32;
                self.k_polish.set_val(6, &off_i)?;
                self.k_polish.dispatch_1d(batch * wg, Some(wg))?;
                offset += batch;
                if offset < committed.len() {
                    self.engine.ctx.flush()?;
                }
            }

            self.engine.ctx.read_slice(&d_shapes, 0, &mut updated)?;
            let pass_changed = (resume_prefix_drawables..committed.len()).any(|i| {
                updated[i].r != committed[i].r
                    || updated[i].g != committed[i].g
                    || updated[i].b != committed[i].b
            });
            if !pass_changed {
                break;
            }

            self.reset_canvas_and_rasterize(bg_color, &updated)?;
            let err_new = self.compute_total_canvas_error()?;
            if err_new < best_err {
                best_err = err_new;
                committed.copy_from_slice(&updated);
            } else {
                self.reset_canvas_and_rasterize(bg_color, &committed)?;
                break;
            }
        }

        let mut changed = 0usize;
        for i in resume_prefix_drawables..shapes.len() {
            if committed[i].r != shapes[i].r
                || committed[i].g != shapes[i].g
                || committed[i].b != shapes[i].b
            {
                shapes[i].r = committed[i].r;
                shapes[i].g = committed[i].g;
                shapes[i].b = committed[i].b;
                changed += 1;
            }
        }
        Ok(changed)
    }

    pub fn update_error_grid_and_cdf(&self, dirty_shapes: Option<&[GpuShape]>) -> Result<(), String> {
        let total_cells = (self.grid_size as usize) * (self.grid_size as usize);
        let wg = self.engine.eval_wg_size;

        let (dirty_only, num_dirty): (i32, i32) = match dirty_shapes {
            Some(list) if !list.is_empty() && list.len() <= 64 => {
                let mut boxes = Vec::with_capacity(list.len() * 4);
                for sh in list {
                    boxes.push(sh.bx0);
                    boxes.push(sh.by0);
                    boxes.push(sh.bx1);
                    boxes.push(sh.by1);
                }
                self.st_dirty_boxes
                    .borrow_mut()
                    .write(&self.engine.ctx, &self.d_dirty_boxes, &boxes)?;
                (1, list.len() as i32)
            }
            _ => (0, 0),
        };

        self.k_err.set_val(5, &dirty_only)?;
        self.k_err.set_val(7, &num_dirty)?;
        self.k_err.dispatch_1d(total_cells * wg, Some(wg))?;
        self.k_cdf.dispatch_1d(CDF_WG_SIZE, Some(CDF_WG_SIZE))?;
        Ok(())
    }

    pub fn scatter_exact_candidates(
        &self,
        shapes: &[GpuShape],
        max_candidates: usize,
    ) -> Result<(), String> {
        if shapes.is_empty() {
            return Ok(());
        }
        let max_i = max_candidates as i32;
        self.k_scatter_exact.set_val(2, &max_i)?;
        for chunk in shapes.chunks(128) {
            let n = chunk.len();
            let n_i = n as i32;
            self.st_scatter_shapes
                .borrow_mut()
                .write(&self.engine.ctx, &self.d_scatter_shapes, chunk)?;
            self.k_scatter_exact.set_val(1, &n_i)?;
            self.k_scatter_exact.dispatch_1d(n, None)?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_candidates(
        &self,
        num_candidates: usize,
        cur_layer: u32,
        stop_at: u32,
        importance_ratio: f32,
        force_opaque: bool,
        posterize_levels: u32,
        seed: u64,
        shape_mode: i32,
        enable_gradients: bool,
        enable_skew: bool,
        dirty_shapes: Option<&[GpuShape]>,
    ) -> Result<Vec<GpuShape>, String> {
        let count = num_candidates.clamp(64, MAX_CANDIDATES_PER_STEP);
        let wg = self.engine.eval_wg_size;
        let warps = self.engine.eval_warps_per_block;
        let block_wg = wg * warps;
        let cur_i = cur_layer as i32;
        let stop_i = stop_at as i32;
        let opaque_i: i32 = if force_opaque { 1 } else { 0 };
        let post_i = posterize_levels as i32;
        let seed_lo = seed as u32;
        let seed_hi = (seed >> 32) as u32;
        let grad_i: i32 = if enable_gradients { 1 } else { 0 };
        let skew_i: i32 = if enable_skew { 1 } else { 0 };

        let prev_valid = self.cache_valid_len.get();
        let (num_dirty, cache_valid_len, refresh_start, refresh_len): (i32, i32, i32, i32) =
            match dirty_shapes {
                Some(list) if !list.is_empty() && list.len() <= 64 && prev_valid == count => {
                    let mut boxes = Vec::with_capacity(list.len() * 4);
                    for sh in list {
                        boxes.push(sh.bx0);
                        boxes.push(sh.by0);
                        boxes.push(sh.bx1);
                        boxes.push(sh.by1);
                    }
                    self.st_dirty_boxes
                        .borrow_mut()
                        .write(&self.engine.ctx, &self.d_dirty_boxes, &boxes)?;
                    let rlen = ((count as f32 * 0.20).round() as usize).clamp(4096, count);
                    let rstart = self.cache_cursor.get() % count;
                    self.cache_cursor.set((rstart + rlen) % count);
                    (list.len() as i32, prev_valid as i32, rstart as i32, rlen as i32)
                }
                _ => {
                    self.cache_cursor.set(0);
                    (0, 0, 0, count as i32)
                }
            };
        let count_i = count as i32;

        self.k_eval.set_val(6, &importance_ratio)?;
        self.k_eval.set_val(9, &cur_i)?;
        self.k_eval.set_val(10, &stop_i)?;
        self.k_eval.set_val(11, &opaque_i)?;
        self.k_eval.set_val(12, &post_i)?;
        self.k_eval.set_val(13, &seed_lo)?;
        self.k_eval.set_val(14, &seed_hi)?;
        self.k_eval.set_val(17, &shape_mode)?;
        self.k_eval.set_val(18, &grad_i)?;
        self.k_eval.set_val(19, &skew_i)?;
        self.k_eval.set_val(32, &num_dirty)?;
        self.k_eval.set_val(33, &cache_valid_len)?;
        self.k_eval.set_val(34, &refresh_start)?;
        self.k_eval.set_val(35, &refresh_len)?;
        self.k_eval.set_val(36, &count_i)?;

        let launch_chunk = if self.engine.compute_units >= 40 {
            65536usize
        } else {
            16384usize
        };
        let mut offset = 0usize;
        while offset < count {
            let batch = (count - offset).min(launch_chunk);
            let off_i = offset as i32;
            self.k_eval.set_val(15, &off_i)?;
            let num_groups = (batch + warps - 1) / warps;
            self.k_eval.dispatch_1d(num_groups * block_wg, Some(block_wg))?;
            offset += batch;
            if offset < count {
                self.engine.ctx.flush()?;
            }
        }

        self.cache_valid_len.set(count);

        let chunk_size = ((count + 511) / 512).max(64);
        let num_chunks = (count + chunk_size - 1) / chunk_size;
        let num_reduced = num_chunks * 2;
        let chunk_i = chunk_size as i32;
        self.k_reduce.set_val(1, &count_i)?;
        self.k_reduce.set_val(2, &chunk_i)?;
        self.k_reduce.dispatch_1d(num_chunks * wg, Some(wg))?;

        let mut out = vec![GpuShape::default(); num_reduced];
        self.engine.ctx.read_slice(&self.d_reduced, 0, &mut out)?;
        Ok(out)
    }

    pub fn eval_exact_batch(
        &self,
        shapes: &mut [GpuShape],
        force_opaque: bool,
        posterize_levels: u32,
        shape_mode: i32,
        enable_gradients: bool,
        enable_skew: bool,
    ) -> Result<(), String> {
        if shapes.is_empty() {
            return Ok(());
        }
        let n = shapes.len().min(128);
        let wg = self.engine.hc_wg_size;
        let opaque_i: i32 = if force_opaque { 1 } else { 0 };
        let post_i = posterize_levels as i32;
        let n_i = n as i32;
        let muts = 1usize;
        let muts_i = muts as i32;
        let zero_f = 0.0f32;
        let zero_i = 0i32;
        let zero_u = 0u32;
        let grad_i: i32 = if enable_gradients { 1 } else { 0 };
        let skew_i: i32 = if enable_skew { 1 } else { 0 };

        self.st_hc_seeds
            .borrow_mut()
            .write(&self.engine.ctx, &self.d_hc_seeds, &shapes[..n])?;
        self.k_hc.set_val(5, &n_i)?;
        self.k_hc.set_val(6, &muts_i)?;
        self.k_hc.set_val(7, &zero_f)?;
        self.k_hc.set_val(8, &zero_f)?;
        self.k_hc.set_val(9, &zero_i)?;
        self.k_hc.set_val(12, &opaque_i)?;
        self.k_hc.set_val(13, &post_i)?;
        self.k_hc.set_val(14, &zero_u)?;
        self.k_hc.set_val(16, &shape_mode)?;
        self.k_hc.set_val(17, &grad_i)?;
        self.k_hc.set_val(18, &skew_i)?;

        self.k_hc.dispatch_1d(n * muts * wg, Some(wg))?;
        if muts == 1 {
            self.engine
                .ctx
                .read_slice(&self.d_hc_mutants, 0, &mut shapes[..n])?;
        } else {
            self.k_hc_reduce.set_val(3, &n_i)?;
            self.k_hc_reduce.set_val(4, &muts_i)?;
            self.k_hc_reduce.set_val(5, &zero_i)?;
            self.k_hc_reduce.dispatch_1d(n * wg, Some(wg))?;
            self.engine
                .ctx
                .read_slice(&self.d_hc_seeds, 0, &mut shapes[..n])?;
        }
        Ok(())
    }

    pub fn verify_exact_stride1(
        &self,
        shapes: &mut [GpuShape],
        force_opaque: bool,
        posterize_levels: u32,
        shape_mode: i32,
        enable_gradients: bool,
        enable_skew: bool,
    ) -> Result<(), String> {
        if shapes.is_empty() {
            return Ok(());
        }
        let n = shapes.len().min(128);
        let wg = self.engine.hc_wg_size;
        let opaque_i: i32 = if force_opaque { 1 } else { 0 };
        let post_i = posterize_levels as i32;
        let n_i = n as i32;
        let muts = 2usize;
        let muts_i = muts as i32;
        let neg_one_f = -1.0f32;
        let zero_f = 0.0f32;
        let one_i = 1i32;
        let zero_i = 0i32;
        let zero_u = 0u32;
        let grad_i: i32 = if enable_gradients { 1 } else { 0 };
        let skew_i: i32 = if enable_skew { 1 } else { 0 };

        self.st_hc_seeds
            .borrow_mut()
            .write(&self.engine.ctx, &self.d_hc_seeds, &shapes[..n])?;
        self.k_hc.set_val(5, &n_i)?;
        self.k_hc.set_val(6, &muts_i)?;
        self.k_hc.set_val(7, &neg_one_f)?;
        self.k_hc.set_val(8, &zero_f)?;
        self.k_hc.set_val(9, &one_i)?;
        self.k_hc.set_val(12, &opaque_i)?;
        self.k_hc.set_val(13, &post_i)?;
        self.k_hc.set_val(14, &zero_u)?;
        self.k_hc.set_val(16, &shape_mode)?;
        self.k_hc.set_val(17, &grad_i)?;
        self.k_hc.set_val(18, &skew_i)?;

        self.k_hc.dispatch_1d(n * muts * wg, Some(wg))?;
        if muts == 1 {
            self.engine
                .ctx
                .read_slice(&self.d_hc_mutants, 0, &mut shapes[..n])?;
        } else {
            self.k_hc_reduce.set_val(3, &n_i)?;
            self.k_hc_reduce.set_val(4, &muts_i)?;
            self.k_hc_reduce.set_val(5, &zero_i)?;
            self.k_hc_reduce.dispatch_1d(n * wg, Some(wg))?;
            self.engine
                .ctx
                .read_slice(&self.d_hc_seeds, 0, &mut shapes[..n])?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hill_climb_batch(
        &self,
        seeds: &mut [GpuShape],
        mutated_samples: u32,
        force_opaque: bool,
        posterize_levels: u32,
        seed: u64,
        cur_layer: u32,
        shape_mode: i32,
        enable_gradients: bool,
        enable_skew: bool,
    ) -> Result<(), String> {
        if seeds.is_empty() {
            return Ok(());
        }
        let k = seeds.len().min(128);
        let wg = self.engine.hc_wg_size;
        let base_muts = (mutated_samples as usize / (4 * k)).clamp(64, MAX_HC_MUTANTS_PER_SEED);
        let round_scales: [f32; 6] = [1.0, 0.55, 0.28, 0.14, 0.07, 0.035];
        let round_mults: [f32; 6] = [1.0, 0.85, 0.70, 0.55, 0.45, 0.40];
        let max_dim = self.width.max(self.height) as f32;
        let max_drift: f32 = if k > 1 {
            (max_dim * 0.018).clamp(24.0, 40.0)
        } else {
            (max_dim * 0.035).clamp(44.0, 96.0)
        };
        let enforce_pad: i32 = if k > 1 { 1 } else { 0 };

        let opaque_i: i32 = if force_opaque { 1 } else { 0 };
        let post_i = posterize_levels as i32;
        let k_i = k as i32;
        let grad_i: i32 = if enable_gradients { 1 } else { 0 };
        let skew_i: i32 = if enable_skew { 1 } else { 0 };

        self.st_hc_seeds
            .borrow_mut()
            .write(&self.engine.ctx, &self.d_hc_seeds, &seeds[..k])?;
        if k > 1 {
            let mut boxes = Vec::with_capacity(k * 4);
            for s in &seeds[..k] {
                let pad = adaptive_pad(s, 48);
                boxes.push(s.bx0 - pad);
                boxes.push(s.by0 - pad);
                boxes.push(s.bx1 + pad);
                boxes.push(s.by1 + pad);
            }
            self.st_hc_orig_boxes
                .borrow_mut()
                .write(&self.engine.ctx, &self.d_hc_orig_boxes, &boxes)?;
        }

        self.k_hc.set_val(5, &k_i)?;
        self.k_hc.set_val(8, &max_drift)?;
        self.k_hc.set_val(12, &opaque_i)?;
        self.k_hc.set_val(13, &post_i)?;
        self.k_hc.set_val(16, &shape_mode)?;
        self.k_hc.set_val(17, &grad_i)?;
        self.k_hc.set_val(18, &skew_i)?;

        self.k_hc_reduce.set_val(3, &k_i)?;
        self.k_hc_reduce.set_val(5, &enforce_pad)?;

        for (r_idx, &r_scale) in round_scales.iter().enumerate() {
            let r_muts = (((base_muts as f32) * round_mults[r_idx]).round() as usize)
                .clamp(32, MAX_HC_MUTANTS_PER_SEED);
            let m_i = r_muts as i32;
            let salt = (seed as u32)
                .wrapping_add(cur_layer.wrapping_mul(0x9E37_79B9))
                .wrapping_add((r_idx as u32).wrapping_mul(0x85EB_CA6B));
            let polish_color: i32 = if r_idx == round_scales.len() - 1 { 1 } else { 0 };

            self.k_hc.set_val(6, &m_i)?;
            self.k_hc.set_val(7, &r_scale)?;
            self.k_hc.set_val(9, &polish_color)?;
            self.k_hc.set_val(14, &salt)?;
            self.k_hc_reduce.set_val(4, &m_i)?;

            self.k_hc.dispatch_1d(k * r_muts * wg, Some(wg))?;
            self.k_hc_reduce.dispatch_1d(k * wg, Some(wg))?;
        }

        let may_need_stride1 = seeds[..k].iter().any(|s| {
            let pad = if k > 1 {
                adaptive_pad(s, 48) as i64
            } else {
                max_drift.ceil() as i64
            };
            let bw = ((s.bx1 - s.bx0 + 1).max(1) as i64) + 2 * pad;
            let bh = ((s.by1 - s.by0 + 1).max(1) as i64) + 2 * pad;
            bw * bh > 32768
        });
        if may_need_stride1 {
            // Fold exact stride-1 verification onto GPU before the single blocking readback.
            let v_muts = 2usize;
            let v_muts_i = v_muts as i32;
            let neg_one_f = -1.0f32;
            let zero_f = 0.0f32;
            let one_i = 1i32;
            let zero_i = 0i32;
            let zero_u = 0u32;
            self.k_hc.set_val(6, &v_muts_i)?;
            self.k_hc.set_val(7, &neg_one_f)?;
            self.k_hc.set_val(8, &zero_f)?;
            self.k_hc.set_val(9, &one_i)?;
            self.k_hc.set_val(14, &zero_u)?;
            self.k_hc_reduce.set_val(4, &v_muts_i)?;
            self.k_hc_reduce.set_val(5, &zero_i)?;
            self.k_hc.dispatch_1d(k * v_muts * wg, Some(wg))?;
            self.k_hc_reduce.dispatch_1d(k * wg, Some(wg))?;
        }

        self.engine.ctx.read_slice(&self.d_hc_seeds, 0, &mut seeds[..k])?;
        Ok(())
    }

    fn dispatch_preview_kernel(
        &self,
        max_preview_size: u32,
        has_transparency: bool,
    ) -> Result<(u32, u32), String> {
        let w = self.width;
        let h = self.height;
        let max_dim = w.max(h);
        let (pw, ph) = if max_preview_size > 0 && max_dim > max_preview_size {
            let ratio = max_preview_size as f64 / max_dim as f64;
            (
                ((w as f64 * ratio).round() as u32).max(1),
                ((h as f64 * ratio).round() as u32).max(1),
            )
        } else {
            (w, h)
        };
        let pw_i = pw as i32;
        let ph_i = ph as i32;
        let has_trans_i: i32 = if has_transparency { 1 } else { 0 };

        self.k_preview.set_val(4, &pw_i)?;
        self.k_preview.set_val(5, &ph_i)?;
        self.k_preview.set_val(6, &has_trans_i)?;

        let [lx, ly] = self.engine.wg_2d;
        let gx = (((pw as usize) + lx - 1) / lx) * lx;
        let gy = (((ph as usize) + ly - 1) / ly) * ly;
        self.k_preview.dispatch_2d([gx, gy], Some([lx, ly]))?;
        Ok((pw, ph))
    }

    pub fn read_preview_rgba(
        &self,
        max_preview_size: u32,
        has_transparency: bool,
    ) -> Result<(u32, u32, Vec<u8>), String> {
        let (pw, ph) = self.dispatch_preview_kernel(max_preview_size, has_transparency)?;
        let mut out = vec![0u8; (pw as usize) * (ph as usize) * 4];
        self.engine.ctx.read_slice(&self.d_preview_rgba, 0, &mut out)?;
        Ok((pw, ph, out))
    }

    pub fn enqueue_preview_rgba(
        &self,
        max_preview_size: u32,
        has_transparency: bool,
        cur_layer: u32,
        stop_at: u32,
    ) -> Result<PendingPreview<'a>, String> {
        let (pw, ph) = self.dispatch_preview_kernel(max_preview_size, has_transparency)?;
        let mut buf = vec![0u8; (pw as usize) * (ph as usize) * 4];
        let event = unsafe {
            self.engine
                .ctx
                .read_slice_async(&self.d_preview_rgba, 0, &mut buf)?
        };
        let pending = PendingPreview {
            pw,
            ph,
            cur_layer,
            stop_at,
            event,
            buf,
        };
        self.engine.ctx.flush()?;
        Ok(pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_rotated_rect_record_with_half_extents() {
        let rec = ShapeRecord {
            shape_type: 2,
            data: vec![120.0, 80.0, 40.0, 20.0, 35.0],
            color: [10, 20, 30, 200],
            score: -42.5,
        };
        let gpu = shape_record_to_gpu(&rec, 400, 400).expect("valid type 2");
        assert_eq!(gpu.shape_type, 2);
        assert_eq!(gpu.w, 20.0);
        assert_eq!(gpu.h, 10.0);
        assert_eq!(gpu.rot_deg, 35.0);
        assert!(gpu.bx0 < 120 && gpu.bx1 > 120);
        assert!(gpu.by0 < 80 && gpu.by1 > 80);

        let back = gpu_shape_to_record(&gpu);
        assert_eq!(back.shape_type, 2);
        assert_eq!(back.data, vec![120.0, 80.0, 40.0, 20.0, 35.0]);
        assert_eq!(back.color, [10, 20, 30, 200]);
    }

    #[test]
    fn roundtrips_all_new_primitives_and_skew() {
        for stype in [4u8, 32u8, 64u8, 65u8, 66u8, 67u8, 68u8, 69u8] {
            let mut data = vec![150.0, 90.0, 60.0, 30.0, 45.0];
            if stype != 68 {
                data.push(0.25);
            }
            let rec = ShapeRecord {
                shape_type: stype,
                data: data.clone(),
                color: [200, 100, 50, 180],
                score: -12.0,
            };
            let gpu = shape_record_to_gpu(&rec, 400, 400).expect("valid new primitive");
            assert_eq!(gpu.shape_type, stype as i32);
            assert_eq!(gpu.w, 30.0);
            assert_eq!(gpu.h, 15.0);
            assert_eq!(gpu.rot_deg, 45.0);
            let back = gpu_shape_to_record(&gpu);
            assert_eq!(back.shape_type, stype);
            assert_eq!(back.data, data);
            assert_eq!(back.color, [200, 100, 50, 180]);
        }
    }

    #[test]
    fn ellipse_and_sheared_bboxes_clamp_to_image_bounds() {
        let (x0, y0, x1, y1) = compute_ellipse_bbox(0, 0, 50, 40, 30, 100, 80);
        assert_eq!((x0, y0), (0, 0));
        assert!(x1 < 100 && y1 < 80);

        let (x0, y0, x1, y1) = compute_ellipse_bbox(99, 79, 50, 40, 60, 100, 80);
        assert!(x0 >= 0 && y0 >= 0);
        assert_eq!((x1, y1), (99, 79));

        let (x0, y0, x1, y1) = compute_sheared_box_bbox(50, 40, 60, 50, 45, 0.85, 100, 80);
        assert_eq!((x0, y0, x1, y1), (0, 0, 99, 79));
    }

    #[test]
    fn portability_wg_helpers_respect_device_limits() {
        assert_eq!(select_red_wg_size(1024), 256);
        assert_eq!(select_red_wg_size(256), 256);
        assert_eq!(select_red_wg_size(192), 128);
        assert_eq!(select_red_wg_size(64), 64);
        assert_eq!(select_red_wg_size(32), 32);

        assert_eq!(select_wg_2d(512), [16, 16]);
        assert_eq!(select_wg_2d(128), [16, 8]);
        assert_eq!(select_wg_2d(64), [8, 8]);
        assert_eq!(select_wg_2d(32), [8, 4]);
    }
}
