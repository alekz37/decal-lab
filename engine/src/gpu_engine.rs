use crate::batch_select::adaptive_pad;
use crate::image_io::{compute_outside_distance_field, LoadedImage};
use crate::json_io::ShapeRecord;
use crate::opencl_ffi::{ClBuffer, ClContext, ClKernel, ClProgram};

#[repr(C, align(16))]
#[derive(Debug, Clone, Copy, Default)]
pub struct GpuShape {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub rot_deg: i32,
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
}

const _: () = assert!(std::mem::size_of::<GpuShape>() == 48);

#[allow(dead_code)]
pub const EVAL_WG_SIZE: usize = 64;
pub const CDF_WG_SIZE: usize = 256;
pub const REDUCE_CHUNK: usize = 64;
pub const MAX_CANDIDATES_PER_STEP: usize = 262_144;
pub const MAX_HC_MUTANTS_PER_SEED: usize = 256;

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

pub fn compute_rotated_rect_bbox(
    cx: i32,
    cy: i32,
    hw: i32,
    hh: i32,
    rot_deg: i32,
    img_w: i32,
    img_h: i32,
) -> (i32, i32, i32, i32) {
    let theta = (rot_deg as f32).to_radians();
    let s = theta.sin();
    let c = theta.cos();
    let fw = (hw.max(1)) as f32;
    let fh = (hh.max(1)) as f32;
    let hx = ((fw * c).abs() + (fh * s).abs()).ceil() as i32 + 1;
    let hy = ((fw * s).abs() + (fh * c).abs()).ceil() as i32 + 1;
    (
        (cx - hx).max(0),
        (cy - hy).max(0),
        (cx + hx).min(img_w - 1),
        (cy + hy).min(img_h - 1),
    )
}

pub fn shape_record_to_gpu(rec: &ShapeRecord, img_w: i32, img_h: i32) -> Option<GpuShape> {
    if rec.shape_type == 1 && rec.data.len() >= 4 {
        let x = rec.data[0];
        let y = rec.data[1];
        let w = rec.data[2].max(0);
        let h = rec.data[3].max(0);
        let bx0 = (x - (w + 1) / 2).max(0);
        let by0 = (y - (h + 1) / 2).max(0);
        let bx1 = (x + (w + 1) / 2).min(img_w - 1);
        let by1 = (y + (h + 1) / 2).min(img_h - 1);
        Some(GpuShape {
            x,
            y,
            w,
            h,
            rot_deg: 0,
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
        })
    } else if (rec.shape_type == 2 || rec.shape_type == 4 || rec.shape_type == 32) && rec.data.len() >= 5 {
        let x = rec.data[0];
        let y = rec.data[1];
        let hw = ((rec.data[2].max(1) + 1) / 2).max(1);
        let hh = ((rec.data[3].max(1) + 1) / 2).max(1);
        let rot = rec.data[4].rem_euclid(360);
        let (bx0, by0, bx1, by1) = compute_rotated_rect_bbox(x, y, hw, hh, rot, img_w, img_h);
        Some(GpuShape {
            x,
            y,
            w: hw,
            h: hh,
            rot_deg: rot,
            shape_type: rec.shape_type as i32,
            r: rec.color[0],
            g: rec.color[1],
            b: rec.color[2],
            a: rec.color[3],
            delta: rec.score as f32,
            bx0,
            by0,
            bx1,
            by1,
        })
    } else if rec.shape_type == 16 && rec.data.len() >= 5 {
        let x = rec.data[0];
        let y = rec.data[1];
        let w = rec.data[2].max(1);
        let h = rec.data[3].max(1);
        let rot = rec.data[4].rem_euclid(360);
        let (bx0, by0, bx1, by1) = compute_ellipse_bbox(x, y, w, h, rot, img_w, img_h);
        Some(GpuShape {
            x,
            y,
            w,
            h,
            rot_deg: rot,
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
        })
    } else {
        None
    }
}

pub fn gpu_shape_to_record(s: &GpuShape) -> ShapeRecord {
    if s.shape_type == 2 || s.shape_type == 4 || s.shape_type == 32 {
        ShapeRecord {
            shape_type: s.shape_type as u8,
            data: vec![
                s.x,
                s.y,
                s.w.max(1) * 2,
                s.h.max(1) * 2,
                s.rot_deg.rem_euclid(360),
            ],
            color: [s.r, s.g, s.b, s.a],
            score: s.delta as f64,
        }
    } else {
        ShapeRecord {
            shape_type: 16,
            data: vec![s.x, s.y, s.w.max(1), s.h.max(1), s.rot_deg.rem_euclid(360)],
            color: [s.r, s.g, s.b, s.a],
            score: s.delta as f64,
        }
    }
}

pub struct GpuEngine {
    pub ctx: ClContext,
    pub width: u32,
    pub height: u32,
    pub eval_wg_size: usize,
    program_src: String,
}

impl GpuEngine {
    pub fn new(width: u32, height: u32) -> Result<Self, String> {
        let ctx = ClContext::create_best_gpu()?;
        let dev = &ctx.device;
        let is_nvidia = dev.vendor.to_ascii_lowercase().contains("nvidia");
        let eval_wg_size = if is_nvidia {
            32usize.min(dev.max_work_group_size)
        } else {
            64usize.min(dev.max_work_group_size)
        }
        .max(16);
        println!(
            "OpenCL: Selected device \"{}\" (Vendor: \"{}\", GPU: {}, Discrete: {}, VRAM: {}MB, Compute Units: {})",
            dev.display_name(),
            dev.vendor,
            dev.is_gpu,
            dev.is_discrete,
            dev.vram_mb,
            dev.compute_units
        );
        println!("Backend: OpenCL");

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

        Ok(Self {
            ctx,
            width,
            height,
            eval_wg_size,
            program_src,
        })
    }

    pub fn build_program(&self) -> Result<ClProgram<'_>, String> {
        let opts = format!("-DEVAL_WG_SIZE={}", self.eval_wg_size);
        self.ctx.build_program(&self.program_src, &opts)
    }

    pub fn init_session<'a>(
        &'a self,
        prog: &'a ClProgram<'a>,
        img: &LoadedImage,
        bg_color: [u8; 4],
        grid_size: u32,
        perceptual_weight: f32,
    ) -> Result<GpuSession<'a>, String> {
        let total_pixels = (self.width as usize) * (self.height as usize);
        let d_target_rgba = self.ctx.alloc_ro_copy(&img.rgba)?;
        let d_target_lab = self.ctx.alloc_rw(total_pixels * 16)?;
        let d_target_alpha = self.ctx.alloc_rw(total_pixels)?;
        let trans_dist = compute_outside_distance_field(
            &img.rgba,
            self.width,
            self.height,
            img.has_transparency,
        );
        let d_trans_dist = self.ctx.alloc_ro_copy(&trans_dist)?;
        let d_canvas_rgb = self.ctx.alloc_rw(total_pixels * 16)?;
        let d_canvas_lab = self.ctx.alloc_rw(total_pixels * 16)?;
        let d_grad_angle = self.ctx.alloc_rw(total_pixels * 4)?;
        let d_grad_mag = self.ctx.alloc_rw(total_pixels * 4)?;
        let d_preview_rgba = self.ctx.alloc_rw(total_pixels * 4)?;

        let grid_cells = (grid_size as usize) * (grid_size as usize);
        let d_error_grid = self.ctx.alloc_rw(grid_cells * 4)?;
        let d_error_cdf = self.ctx.alloc_rw(grid_cells * 4)?;
        let d_dirty_boxes = self.ctx.alloc_rw(64 * 4 * 4)?;

        let max_cands = MAX_CANDIDATES_PER_STEP;
        let max_reduced = (max_cands + REDUCE_CHUNK - 1) / REDUCE_CHUNK;
        let d_candidates = self.ctx.alloc_rw(max_cands * std::mem::size_of::<GpuShape>())?;
        let d_reduced = self.ctx.alloc_rw(max_reduced * std::mem::size_of::<GpuShape>())?;
        let d_hc_seeds = self.ctx.alloc_rw(128 * std::mem::size_of::<GpuShape>())?;
        let d_hc_mutants = self
            .ctx
            .alloc_rw(128 * MAX_HC_MUTANTS_PER_SEED * std::mem::size_of::<GpuShape>())?;
        let d_hc_orig_boxes = self.ctx.alloc_rw(128 * 4 * 4)?;
        let d_rast_shapes = self.ctx.alloc_rw(64 * std::mem::size_of::<GpuShape>())?;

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
        let local = 256usize;
        let global = ((total_pixels + local - 1) / local) * local;
        k_init.dispatch_1d(global, Some(local))?;

        let k_grad = prog.kernel("compute_target_gradients")?;
        let w_i = self.width as i32;
        let h_i = self.height as i32;
        k_grad.set_buf(0, &d_target_lab)?;
        k_grad.set_buf(1, &d_target_alpha)?;
        k_grad.set_buf(2, &d_grad_angle)?;
        k_grad.set_buf(3, &d_grad_mag)?;
        k_grad.set_val(4, &w_i)?;
        k_grad.set_val(5, &h_i)?;
        let lx = 16usize;
        let ly = 16usize;
        let gx = (((self.width as usize) + lx - 1) / lx) * lx;
        let gy = (((self.height as usize) + ly - 1) / ly) * ly;
        k_grad.dispatch_2d([gx, gy], Some([lx, ly]))?;

        let k_pweight = prog.kernel("compute_pixel_weights")?;
        k_pweight.set_buf(0, &d_target_lab)?;
        k_pweight.set_buf(1, &d_target_alpha)?;
        k_pweight.set_buf(2, &d_grad_mag)?;
        k_pweight.set_buf(3, &d_trans_dist)?;
        k_pweight.set_val(4, &w_i)?;
        k_pweight.set_val(5, &h_i)?;
        k_pweight.set_val(6, &perceptual_weight)?;
        k_pweight.dispatch_2d([gx, gy], Some([lx, ly]))?;

        if perceptual_weight > 0.0 {
            let num_groups = 256usize;
            let wg = 256usize;
            let d_partial_sums = self.ctx.alloc_rw(num_groups * 4)?;
            let d_partial_counts = self.ctx.alloc_rw(num_groups * 4)?;
            let k_pw_reduce = prog.kernel("reduce_pixel_weight_sums")?;
            k_pw_reduce.set_buf(0, &d_target_lab)?;
            k_pw_reduce.set_val(1, &total_i32)?;
            k_pw_reduce.set_buf(2, &d_partial_sums)?;
            k_pw_reduce.set_buf(3, &d_partial_counts)?;
            k_pw_reduce.dispatch_1d(num_groups * wg, Some(wg))?;

            let mut partial_sums = vec![0.0f32; num_groups];
            let mut partial_counts = vec![0.0f32; num_groups];
            self.ctx.read_slice(&d_partial_sums, 0, &mut partial_sums)?;
            self.ctx.read_slice(&d_partial_counts, 0, &mut partial_counts)?;
            let total_sum: f64 = partial_sums.iter().map(|&v| v as f64).sum();
            let total_count: f64 = partial_counts.iter().map(|&v| v as f64).sum();
            if total_sum > 1e-3 && total_count > 0.0 {
                let scale = (total_count / total_sum) as f32;
                if (scale - 1.0).abs() > 1e-5 {
                    let k_pw_scale = prog.kernel("scale_pixel_weights")?;
                    k_pw_scale.set_buf(0, &d_target_lab)?;
                    k_pw_scale.set_val(1, &total_i32)?;
                    k_pw_scale.set_val(2, &scale)?;
                    k_pw_scale.dispatch_1d(global, Some(local))?;
                }
            }
        }

        let k_refresh_err = prog.kernel("refresh_canvas_errors")?;
        k_refresh_err.set_buf(0, &d_target_lab)?;
        k_refresh_err.set_buf(1, &d_canvas_lab)?;
        k_refresh_err.set_val(2, &total_i32)?;
        k_refresh_err.dispatch_1d(global, Some(local))?;
        self.ctx.finish()?;
        drop(d_trans_dist);

        let k_eval = prog.kernel("generate_and_eval_candidates")?;
        let k_reduce = prog.kernel("reduce_best_per_chunk")?;
        let k_hc = prog.kernel("hill_climb_step")?;
        let k_hc_reduce = prog.kernel("reduce_hc_winners")?;
        let k_err = prog.kernel("compute_error_grid_cells")?;
        let k_cdf = prog.kernel("build_error_cdf")?;
        let k_rast = prog.kernel("rasterize_shapes_region")?;
        let k_reset = prog.kernel("reset_canvas_to_bg")?;
        let k_vis = prog.kernel("mark_visible_shapes")?;
        let k_preview = prog.kernel("downsample_canvas_preview")?;

        // Pre-bind invariant buffer and image dimension arguments once per session.
        let g_i = grid_size as i32;
        let total_cells_i32 = (grid_size * grid_size) as i32;

        k_eval.set_buf(0, &d_target_lab)?;
        k_eval.set_buf(1, &d_canvas_lab)?;
        k_eval.set_buf(2, &d_error_cdf)?;
        k_eval.set_buf(3, &d_grad_angle)?;
        k_eval.set_buf(4, &d_grad_mag)?;
        k_eval.set_val(5, &g_i)?;
        k_eval.set_val(7, &w_i)?;
        k_eval.set_val(8, &h_i)?;
        k_eval.set_buf(16, &d_candidates)?;

        k_reduce.set_buf(0, &d_candidates)?;
        k_reduce.set_buf(3, &d_reduced)?;

        k_hc.set_buf(0, &d_target_rgba)?;
        k_hc.set_buf(1, &d_target_lab)?;
        k_hc.set_buf(2, &d_canvas_rgb)?;
        k_hc.set_buf(3, &d_canvas_lab)?;
        k_hc.set_buf(4, &d_hc_seeds)?;
        k_hc.set_val(10, &w_i)?;
        k_hc.set_val(11, &h_i)?;
        k_hc.set_buf(15, &d_hc_mutants)?;

        k_hc_reduce.set_buf(0, &d_hc_mutants)?;
        k_hc_reduce.set_buf(1, &d_hc_seeds)?;
        k_hc_reduce.set_buf(2, &d_hc_orig_boxes)?;

        k_err.set_buf(0, &d_canvas_lab)?;
        k_err.set_buf(1, &d_error_grid)?;
        k_err.set_val(2, &g_i)?;
        k_err.set_val(3, &w_i)?;
        k_err.set_val(4, &h_i)?;
        k_err.set_buf(6, &d_dirty_boxes)?;

        k_cdf.set_buf(0, &d_error_grid)?;
        k_cdf.set_buf(1, &d_error_cdf)?;
        k_cdf.set_val(2, &total_cells_i32)?;

        k_rast.set_buf(0, &d_canvas_rgb)?;
        k_rast.set_buf(1, &d_canvas_lab)?;
        k_rast.set_buf(2, &d_target_lab)?;
        k_rast.set_buf(3, &d_rast_shapes)?;
        k_rast.set_val(5, &w_i)?;

        k_reset.set_buf(0, &d_canvas_rgb)?;
        k_reset.set_buf(1, &d_canvas_lab)?;
        k_reset.set_buf(2, &d_target_lab)?;
        k_reset.set_val(3, &total_i32)?;

        k_preview.set_buf(0, &d_canvas_rgb)?;
        k_preview.set_buf(1, &d_target_rgba)?;
        k_preview.set_val(2, &w_i)?;
        k_preview.set_val(3, &h_i)?;
        k_preview.set_buf(7, &d_preview_rgba)?;

        Ok(GpuSession {
            engine: self,
            grid_size,
            d_target_rgba,
            d_target_lab,
            d_target_alpha,
            d_canvas_rgb,
            d_canvas_lab,
            d_grad_angle,
            d_grad_mag,
            d_error_grid,
            d_error_cdf,
            d_dirty_boxes,
            d_candidates,
            d_reduced,
            d_hc_seeds,
            d_hc_mutants,
            d_hc_orig_boxes,
            d_rast_shapes,
            d_preview_rgba,
            k_eval,
            k_reduce,
            k_hc,
            k_hc_reduce,
            k_err,
            k_cdf,
            k_rast,
            k_reset,
            k_vis,
            k_preview,
        })
    }
}

pub struct GpuSession<'a> {
    engine: &'a GpuEngine,
    pub grid_size: u32,
    #[allow(dead_code)]
    d_target_rgba: ClBuffer<'a>,
    #[allow(dead_code)]
    d_target_lab: ClBuffer<'a>,
    d_target_alpha: ClBuffer<'a>,
    #[allow(dead_code)]
    d_canvas_rgb: ClBuffer<'a>,
    #[allow(dead_code)]
    d_canvas_lab: ClBuffer<'a>,
    #[allow(dead_code)]
    d_grad_angle: ClBuffer<'a>,
    #[allow(dead_code)]
    d_grad_mag: ClBuffer<'a>,
    #[allow(dead_code)]
    d_error_grid: ClBuffer<'a>,
    #[allow(dead_code)]
    d_error_cdf: ClBuffer<'a>,
    d_dirty_boxes: ClBuffer<'a>,
    #[allow(dead_code)]
    d_candidates: ClBuffer<'a>,
    d_reduced: ClBuffer<'a>,
    d_hc_seeds: ClBuffer<'a>,
    d_hc_mutants: ClBuffer<'a>,
    d_hc_orig_boxes: ClBuffer<'a>,
    d_rast_shapes: ClBuffer<'a>,
    d_preview_rgba: ClBuffer<'a>,
    k_eval: ClKernel<'a>,
    k_reduce: ClKernel<'a>,
    k_hc: ClKernel<'a>,
    k_hc_reduce: ClKernel<'a>,
    k_err: ClKernel<'a>,
    k_cdf: ClKernel<'a>,
    k_rast: ClKernel<'a>,
    k_reset: ClKernel<'a>,
    k_vis: ClKernel<'a>,
    k_preview: ClKernel<'a>,
}

impl GpuSession<'_> {
    pub fn rasterize_shapes(&self, shapes: &[GpuShape]) -> Result<(), String> {
        if shapes.is_empty() {
            return Ok(());
        }
        let w = self.engine.width as i32;
        let h = self.engine.height as i32;
        let lx = 16usize;
        let ly = 16usize;

        for chunk in shapes.chunks(64) {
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

            let bw = (ux1 - ux0 + 1) as usize;
            let bh = (uy1 - uy0 + 1) as usize;
            let gx = ((bw + lx - 1) / lx) * lx;
            let gy = ((bh + ly - 1) / ly) * ly;

            self.engine.ctx.write_slice(&self.d_rast_shapes, 0, chunk)?;
            let count = chunk.len() as i32;
            self.k_rast.set_val(4, &count)?;
            self.k_rast.set_val(6, &ux0)?;
            self.k_rast.set_val(7, &uy0)?;
            self.k_rast.set_val(8, &ux1)?;
            self.k_rast.set_val(9, &uy1)?;
            self.k_rast.dispatch_2d([gx, gy], Some([lx, ly]))?;
        }
        Ok(())
    }

    pub fn reset_canvas_and_rasterize(
        &self,
        bg_color: [u8; 4],
        shapes: &[GpuShape],
    ) -> Result<(), String> {
        let total_pixels = (self.engine.width as usize) * (self.engine.height as usize);
        let bg_r = bg_color[0] as f32;
        let bg_g = bg_color[1] as f32;
        let bg_b = bg_color[2] as f32;
        let bg_a = bg_color[3] as f32;

        self.k_reset.set_val(4, &bg_r)?;
        self.k_reset.set_val(5, &bg_g)?;
        self.k_reset.set_val(6, &bg_b)?;
        self.k_reset.set_val(7, &bg_a)?;
        let local = 256usize;
        let global = ((total_pixels + local - 1) / local) * local;
        self.k_reset.dispatch_1d(global, Some(local))?;

        self.rasterize_shapes(shapes)
    }

    pub fn find_visible_shape_flags(&self, shapes: &[GpuShape]) -> Result<Vec<bool>, String> {
        if shapes.is_empty() {
            return Ok(Vec::new());
        }
        let d_shapes = self.engine.ctx.alloc_ro_copy(shapes)?;
        let zeros = vec![0u32; shapes.len()];
        let d_vis = self.engine.ctx.alloc_rw(shapes.len() * std::mem::size_of::<u32>())?;
        self.engine.ctx.write_slice(&d_vis, 0, &zeros)?;

        let count = shapes.len() as i32;
        let w = self.engine.width as i32;
        let h = self.engine.height as i32;
        self.k_vis.set_buf(0, &self.d_target_alpha)?;
        self.k_vis.set_buf(1, &d_shapes)?;
        self.k_vis.set_val(2, &count)?;
        self.k_vis.set_buf(3, &d_vis)?;
        self.k_vis.set_val(4, &w)?;
        self.k_vis.set_val(5, &h)?;

        let lx = 16usize;
        let ly = 16usize;
        let gx = (((self.engine.width as usize) + lx - 1) / lx) * lx;
        let gy = (((self.engine.height as usize) + ly - 1) / ly) * ly;
        self.k_vis.dispatch_2d([gx, gy], Some([lx, ly]))?;

        let mut flags = vec![0u32; shapes.len()];
        self.engine.ctx.read_slice(&d_vis, 0, &mut flags)?;
        Ok(flags.into_iter().map(|v| v != 0).collect())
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
                self.engine.ctx.write_slice(&self.d_dirty_boxes, 0, &boxes)?;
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
        rect_prob: f32,
    ) -> Result<Vec<GpuShape>, String> {
        let count = num_candidates.clamp(64, MAX_CANDIDATES_PER_STEP);
        let wg = self.engine.eval_wg_size;
        let cur_i = cur_layer as i32;
        let stop_i = stop_at as i32;
        let opaque_i: i32 = if force_opaque { 1 } else { 0 };
        let post_i = posterize_levels as i32;
        let seed_lo = seed as u32;
        let seed_hi = (seed >> 32) as u32;

        self.k_eval.set_val(6, &importance_ratio)?;
        self.k_eval.set_val(9, &cur_i)?;
        self.k_eval.set_val(10, &stop_i)?;
        self.k_eval.set_val(11, &opaque_i)?;
        self.k_eval.set_val(12, &post_i)?;
        self.k_eval.set_val(13, &seed_lo)?;
        self.k_eval.set_val(14, &seed_hi)?;
        self.k_eval.set_val(17, &shape_mode)?;
        self.k_eval.set_val(18, &rect_prob)?;

        let launch_chunk = if self.engine.ctx.device.compute_units >= 40 {
            65536usize
        } else {
            16384usize
        };
        let mut offset = 0usize;
        while offset < count {
            let batch = (count - offset).min(launch_chunk);
            let off_i = offset as i32;
            self.k_eval.set_val(15, &off_i)?;
            self.k_eval.dispatch_1d(batch * wg, Some(wg))?;
            offset += batch;
            if offset < count {
                self.engine.ctx.flush()?;
            }
        }

        let chunk_size = ((count + 511) / 512).max(64);
        let num_reduced = (count + chunk_size - 1) / chunk_size;
        let count_i = count as i32;
        let chunk_i = chunk_size as i32;
        self.k_reduce.set_val(1, &count_i)?;
        self.k_reduce.set_val(2, &chunk_i)?;
        self.k_reduce.dispatch_1d(num_reduced * wg, Some(wg))?;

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
    ) -> Result<(), String> {
        if shapes.is_empty() {
            return Ok(());
        }
        let n = shapes.len().min(128);
        let wg = self.engine.eval_wg_size;
        let opaque_i: i32 = if force_opaque { 1 } else { 0 };
        let post_i = posterize_levels as i32;
        let n_i = n as i32;
        let muts_i = 1i32;
        let zero_f = 0.0f32;
        let zero_i = 0i32;
        let zero_u = 0u32;

        self.engine.ctx.write_slice(&self.d_hc_seeds, 0, &shapes[..n])?;
        self.k_hc.set_val(5, &n_i)?;
        self.k_hc.set_val(6, &muts_i)?;
        self.k_hc.set_val(7, &zero_f)?;
        self.k_hc.set_val(8, &zero_f)?;
        self.k_hc.set_val(9, &zero_i)?;
        self.k_hc.set_val(12, &opaque_i)?;
        self.k_hc.set_val(13, &post_i)?;
        self.k_hc.set_val(14, &zero_u)?;
        self.k_hc.set_val(16, &shape_mode)?;

        self.k_hc.dispatch_1d(n * wg, Some(wg))?;
        self.engine.ctx.read_slice(&self.d_hc_mutants, 0, &mut shapes[..n])?;
        Ok(())
    }

    pub fn hill_climb_batch(
        &self,
        seeds: &mut [GpuShape],
        mutated_samples: u32,
        force_opaque: bool,
        posterize_levels: u32,
        seed: u64,
        cur_layer: u32,
        shape_mode: i32,
    ) -> Result<(), String> {
        if seeds.is_empty() {
            return Ok(());
        }
        let k = seeds.len().min(128);
        let wg = self.engine.eval_wg_size;
        let base_muts = (mutated_samples as usize / (4 * k)).clamp(64, MAX_HC_MUTANTS_PER_SEED);
        let round_scales: [f32; 6] = [1.0, 0.55, 0.28, 0.14, 0.07, 0.035];
        let round_mults: [f32; 6] = [1.0, 0.85, 0.70, 0.55, 0.45, 0.40];
        let max_drift: f32 = if k > 1 { 16.0 } else { 64.0 };
        let enforce_pad: i32 = if k > 1 { 1 } else { 0 };

        let opaque_i: i32 = if force_opaque { 1 } else { 0 };
        let post_i = posterize_levels as i32;
        let k_i = k as i32;

        self.engine.ctx.write_slice(&self.d_hc_seeds, 0, &seeds[..k])?;
        if k > 1 {
            let mut boxes = Vec::with_capacity(k * 4);
            for s in &seeds[..k] {
                let pad = adaptive_pad(s, 48);
                boxes.push(s.bx0 - pad);
                boxes.push(s.by0 - pad);
                boxes.push(s.bx1 + pad);
                boxes.push(s.by1 + pad);
            }
            self.engine.ctx.write_slice(&self.d_hc_orig_boxes, 0, &boxes)?;
        }

        self.k_hc.set_val(5, &k_i)?;
        self.k_hc.set_val(8, &max_drift)?;
        self.k_hc.set_val(12, &opaque_i)?;
        self.k_hc.set_val(13, &post_i)?;
        self.k_hc.set_val(16, &shape_mode)?;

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

        self.engine.ctx.read_slice(&self.d_hc_seeds, 0, &mut seeds[..k])?;
        Ok(())
    }

    pub fn read_preview_rgba(
        &self,
        max_preview_size: u32,
        has_transparency: bool,
    ) -> Result<(u32, u32, Vec<u8>), String> {
        let w = self.engine.width;
        let h = self.engine.height;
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

        let lx = 16usize;
        let ly = 16usize;
        let gx = (((pw as usize) + lx - 1) / lx) * lx;
        let gy = (((ph as usize) + ly - 1) / ly) * ly;
        self.k_preview.dispatch_2d([gx, gy], Some([lx, ly]))?;

        let mut out = vec![0u8; (pw as usize) * (ph as usize) * 4];
        self.engine.ctx.read_slice(&self.d_preview_rgba, 0, &mut out)?;
        Ok((pw, ph, out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_rotated_rect_record_with_half_extents() {
        let rec = ShapeRecord {
            shape_type: 2,
            data: vec![120, 80, 40, 20, 35],
            color: [10, 20, 30, 200],
            score: -42.5,
        };
        let gpu = shape_record_to_gpu(&rec, 400, 400).expect("valid type 2");
        assert_eq!(gpu.shape_type, 2);
        assert_eq!(gpu.w, 20);
        assert_eq!(gpu.h, 10);
        assert_eq!(gpu.rot_deg, 35);
        assert!(gpu.bx0 < 120 && gpu.bx1 > 120);
        assert!(gpu.by0 < 80 && gpu.by1 > 80);

        let back = gpu_shape_to_record(&gpu);
        assert_eq!(back.shape_type, 2);
        assert_eq!(back.data, vec![120, 80, 40, 20, 35]);
        assert_eq!(back.color, [10, 20, 30, 200]);
    }

    #[test]
    fn roundtrips_triangle_and_half_circle_records_with_half_extents() {
        for stype in [4u8, 32u8] {
            let rec = ShapeRecord {
                shape_type: stype,
                data: vec![150, 90, 60, 30, 45],
                color: [200, 100, 50, 180],
                score: -12.0,
            };
            let gpu = shape_record_to_gpu(&rec, 400, 400).expect("valid new primitive");
            assert_eq!(gpu.shape_type, stype as i32);
            assert_eq!(gpu.w, 30);
            assert_eq!(gpu.h, 15);
            assert_eq!(gpu.rot_deg, 45);
            let back = gpu_shape_to_record(&gpu);
            assert_eq!(back.shape_type, stype);
            assert_eq!(back.data, vec![150, 90, 60, 30, 45]);
            assert_eq!(back.color, [200, 100, 50, 180]);
        }
    }
}
