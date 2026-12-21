use crate::json_renderer::{self, ParsedVinylJson};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use egui::epaint::{Mesh, Vertex};
use egui::{
    Color32, ColorImage, Pos2, Rect, TextureFilter, TextureHandle, TextureOptions,
    TextureWrapMode,
};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::SystemTime;

/// Target slot updated when an async image decode/render finishes.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageSlot {
    GenSource,
    GenLivePreview,
    GenPreviewVinyl,
    GenSubjectOverlay,
    ImportPreview,
    ExportPreview,
    CropJsonPreview,
    RegionImage,
    TextPreview,
    IgpRaster,
}

enum DecodeSource {
    Path(PathBuf),
    DataUrl(String),
    VinylJsonFile { path: PathBuf },
    #[allow(dead_code)]
    VinylJsonParsed {
        vinyl: Arc<ParsedVinylJson>,
        max_layers: usize,
    },
}

struct DecodeJob {
    slot: ImageSlot,
    source: DecodeSource,
    max_dim: u32,
    label: String,
    gen: u64,
}

pub enum DecodeOutcome {
    Ready(DecodedImage),
    FallbackJsonRpc {
        slot: ImageSlot,
        path: String,
        gen: u64,
    },
}

pub struct DecodedImage {
    pub slot: ImageSlot,
    pub label: String,
    pub color_image: ColorImage,
    pub orig_size: [u32; 2],
    pub parsed_vinyl: Option<Arc<ParsedVinylJson>>,
    pub gen: u64,
}

type CacheKey = (PathBuf, u32, u64, Option<SystemTime>);

/// Dedicated background worker thread for decoding images and rasterizing vinyl JSON off the UI thread.
pub struct AsyncImageDecoder {
    tx: Sender<DecodeJob>,
    rx: Receiver<DecodeOutcome>,
    next_gen: HashMap<u8, u64>,
    cache: HashMap<CacheKey, (ColorImage, [u32; 2])>,
}

impl AsyncImageDecoder {
    pub fn spawn(ctx: egui::Context) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<DecodeJob>();
        let (out_tx, out_rx) = mpsc::channel::<DecodeOutcome>();

        thread::spawn(move || {
            while let Ok(job) = job_rx.recv() {
                match job.source {
                    DecodeSource::Path(p) => {
                        let decoded = std::fs::read(&p)
                            .ok()
                            .and_then(|bytes| decode_to_color_image(&bytes, job.max_dim));
                        if let Some((color_image, orig_size)) = decoded {
                            let _ = out_tx.send(DecodeOutcome::Ready(DecodedImage {
                                slot: job.slot,
                                label: job.label,
                                color_image,
                                orig_size,
                                parsed_vinyl: None,
                                gen: job.gen,
                            }));
                            ctx.request_repaint();
                        }
                    }
                    DecodeSource::DataUrl(url) => {
                        let decoded = decode_data_url(&url)
                            .and_then(|bytes| decode_to_color_image(&bytes, job.max_dim));
                        if let Some((color_image, orig_size)) = decoded {
                            let _ = out_tx.send(DecodeOutcome::Ready(DecodedImage {
                                slot: job.slot,
                                label: job.label,
                                color_image,
                                orig_size,
                                parsed_vinyl: None,
                                gen: job.gen,
                            }));
                            ctx.request_repaint();
                        }
                    }
                    DecodeSource::VinylJsonFile { path } => {
                        if let Some(vinyl) = json_renderer::parse_vinyl_json_file(&path) {
                            let orig_size = [vinyl.width, vinyl.height];
                            let color_image = json_renderer::render_vinyl_to_color_image(
                                &vinyl,
                                vinyl.shapes.len(),
                                job.max_dim,
                            );
                            let _ = out_tx.send(DecodeOutcome::Ready(DecodedImage {
                                slot: job.slot,
                                label: job.label,
                                color_image,
                                orig_size,
                                parsed_vinyl: Some(Arc::new(vinyl)),
                                gen: job.gen,
                            }));
                        } else {
                            let _ = out_tx.send(DecodeOutcome::FallbackJsonRpc {
                                slot: job.slot,
                                path: path.to_string_lossy().to_string(),
                                gen: job.gen,
                            });
                        }
                        ctx.request_repaint();
                    }
                    DecodeSource::VinylJsonParsed { vinyl, max_layers } => {
                        let color_image = json_renderer::render_vinyl_to_color_image(
                            &vinyl,
                            max_layers,
                            job.max_dim,
                        );
                        let orig_size = [vinyl.width, vinyl.height];
                        let _ = out_tx.send(DecodeOutcome::Ready(DecodedImage {
                            slot: job.slot,
                            label: job.label,
                            color_image,
                            orig_size,
                            parsed_vinyl: Some(vinyl),
                            gen: job.gen,
                        }));
                        ctx.request_repaint();
                    }
                }
            }
        });

        Self {
            tx: job_tx,
            rx: out_rx,
            next_gen: HashMap::new(),
            cache: HashMap::new(),
        }
    }

    fn bump_gen(&mut self, slot: ImageSlot) -> u64 {
        let entry = self.next_gen.entry(slot as u8).or_insert(0);
        *entry += 1;
        *entry
    }

    pub fn is_latest(&self, slot: ImageSlot, gen: u64) -> bool {
        self.next_gen.get(&(slot as u8)).copied().unwrap_or(0) == gen
    }

    /// Request a path decode on the worker thread. Returns immediately with cached image if present.
    pub fn request_path(
        &mut self,
        slot: ImageSlot,
        path: &Path,
        max_dim: u32,
    ) -> Option<(ColorImage, [u32; 2], String)> {
        let gen = self.bump_gen(slot);
        let label = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();

        if let Ok(meta) = std::fs::metadata(path) {
            let key = (
                path.to_path_buf(),
                max_dim,
                meta.len(),
                meta.modified().ok(),
            );
            if let Some((img, orig)) = self.cache.get(&key) {
                return Some((img.clone(), *orig, label));
            }
        }

        let _ = self.tx.send(DecodeJob {
            slot,
            source: DecodeSource::Path(path.to_path_buf()),
            max_dim,
            label,
            gen,
        });
        None
    }

    /// Request a canonical JSON render from disk on the worker thread.
    /// If the file is a typecode payload or unparseable, emits `DecodeOutcome::FallbackJsonRpc`.
    pub fn request_vinyl_file(&mut self, slot: ImageSlot, path: &Path, max_dim: u32) {
        let gen = self.bump_gen(slot);
        let label = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let _ = self.tx.send(DecodeJob {
            slot,
            source: DecodeSource::VinylJsonFile {
                path: path.to_path_buf(),
            },
            max_dim,
            label,
            gen,
        });
    }

    /// Request a canonical JSON render from an already-parsed `ParsedVinylJson` on the worker thread.
    #[allow(dead_code)]
    pub fn request_vinyl_parsed(
        &mut self,
        slot: ImageSlot,
        vinyl: Arc<ParsedVinylJson>,
        max_layers: usize,
        label: String,
        max_dim: u32,
    ) {
        let gen = self.bump_gen(slot);
        let _ = self.tx.send(DecodeJob {
            slot,
            source: DecodeSource::VinylJsonParsed { vinyl, max_layers },
            max_dim,
            label,
            gen,
        });
    }

    /// Request a base64 data URL decode on the worker thread.
    pub fn request_data_url(
        &mut self,
        slot: ImageSlot,
        data_url: String,
        label: String,
        max_dim: u32,
    ) {
        let gen = self.bump_gen(slot);
        let _ = self.tx.send(DecodeJob {
            slot,
            source: DecodeSource::DataUrl(data_url),
            max_dim,
            label,
            gen,
        });
    }

    pub fn try_recv(&self) -> Option<DecodeOutcome> {
        self.rx.try_recv().ok()
    }
}

fn decode_to_color_image(bytes: &[u8], max_dim: u32) -> Option<(ColorImage, [u32; 2])> {
    let img = image::load_from_memory(bytes).ok()?;
    let orig = [img.width(), img.height()];
    let thumb = if max_dim > 0 && (img.width() > max_dim || img.height() > max_dim) {
        img.resize(max_dim, max_dim, image::imageops::FilterType::Lanczos3)
    } else {
        img
    };
    let rgba = thumb.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some((color, orig))
}

/// Snap a screen-space rectangle to physical pixel boundaries to avoid 0.5px bilinear blur.
pub fn snap_rect_to_pixels(rect: Rect, pixels_per_point: f32) -> Rect {
    if !(pixels_per_point.is_finite() && pixels_per_point > 0.0) {
        return rect;
    }
    let snap = |v: f32| (v * pixels_per_point).round() / pixels_per_point;
    Rect::from_min_max(
        Pos2::new(snap(rect.min.x), snap(rect.min.y)),
        Pos2::new(snap(rect.max.x), snap(rect.max.y)),
    )
}

/// Decode a `data:image/...;base64,...` data URL (or raw base64 PNG) into raw bytes.
pub fn decode_data_url(data_url: &str) -> Option<Vec<u8>> {
    let trimmed = data_url.trim();
    let b64_part = match trimmed.find(',') {
        Some(idx) if trimmed.starts_with("data:") => &trimmed[idx + 1..],
        _ => trimmed,
    };
    B64.decode(b64_part.trim()).ok()
}

/// Encode an RGBA buffer as a PNG `data:image/png;base64,...` data URL.
pub fn encode_rgba_png_data_url(width: u32, height: u32, rgba: &[u8]) -> Result<String, String> {
    let img = image::RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| "Invalid RGBA buffer size".to_string())?;
    let mut cursor = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| format!("PNG encode failed: {e}"))?;
    let b64 = B64.encode(cursor.into_inner());
    Ok(format!("data:image/png;base64,{b64}"))
}

/// Load a texture synchronously (used only for tiny icons or explicit modal opens).
pub fn load_texture_from_bytes(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
    max_dim: u32,
) -> Option<(TextureHandle, [u32; 2])> {
    let (color, orig) = decode_to_color_image(bytes, max_dim)?;
    let tex = ctx.load_texture(name, color, TextureOptions::LINEAR);
    Some((tex, orig))
}

/// Load a texture synchronously from a file path on disk (used on explicit modal open).
pub fn load_texture_from_path(
    ctx: &egui::Context,
    name: &str,
    path: &Path,
    max_dim: u32,
) -> Option<(TextureHandle, [u32; 2])> {
    if !path.is_file() {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    load_texture_from_bytes(ctx, name, &bytes, max_dim)
}

fn ensure_checker_texture(
    ctx: &egui::Context,
    cache_key: &str,
    c1: Color32,
    c2: Color32,
) -> egui::TextureId {
    let id = egui::Id::new(cache_key);
    if let Some(handle) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return handle.id();
    }
    let img = ColorImage {
        size: [2, 2],
        pixels: vec![c1, c2, c2, c1],
    };
    let opts = TextureOptions {
        magnification: TextureFilter::Nearest,
        minification: TextureFilter::Nearest,
        wrap_mode: TextureWrapMode::Repeat,
        ..Default::default()
    };
    let handle = ctx.load_texture(cache_key, img, opts);
    let tid = handle.id();
    ctx.data_mut(|d| d.insert_temp(id, handle));
    tid
}

/// Draw a subtle, low-contrast checkerboard matching the HTML studio aesthetic (1 quad/frame).
pub fn draw_checkerboard(painter: &egui::Painter, rect: Rect, tile: f32) {
    let tex_id = ensure_checker_texture(
        painter.ctx(),
        "fp_checker_tex_stage_2x2",
        Color32::from_rgb(0x0a, 0x0b, 0x0e),
        Color32::from_rgb(0x11, 0x13, 0x18),
    );
    let repeat_x = (rect.width() / (tile * 2.0).max(1.0)).max(0.5);
    let repeat_y = (rect.height() / (tile * 2.0).max(1.0)).max(0.5);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(repeat_x, repeat_y));
    painter.image(tex_id, rect, uv, Color32::WHITE);
}

/// Draw a crisp circular checkerboard swatch using a UV-mapped triangle fan.
pub fn draw_checkerboard_circle(painter: &egui::Painter, center: Pos2, radius: f32, tile: f32) {
    let tex_id = ensure_checker_texture(
        painter.ctx(),
        "fp_checker_tex_swatch_2x2",
        Color32::from_rgb(0x24, 0x27, 0x2f),
        Color32::from_rgb(0x3a, 0x3f, 0x4b),
    );
    let segs = 28usize;
    let uv_scale = 1.0 / (tile * 2.0).max(1.0);
    let mut mesh = Mesh::with_texture(tex_id);
    mesh.vertices.push(Vertex {
        pos: center,
        uv: Pos2::new(radius * uv_scale, radius * uv_scale),
        color: Color32::WHITE,
    });
    for i in 0..=segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let dx = a.cos() * radius;
        let dy = a.sin() * radius;
        mesh.vertices.push(Vertex {
            pos: Pos2::new(center.x + dx, center.y + dy),
            uv: Pos2::new((dx + radius) * uv_scale, (dy + radius) * uv_scale),
            color: Color32::WHITE,
        });
    }
    for i in 1..=segs as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(egui::Shape::mesh(mesh));
}
