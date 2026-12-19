#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod embedded_assets;
mod image_util;
mod json_renderer;
mod modals;
mod native_dispatch;
mod rpc;
mod tabs;
mod theme;
mod widgets;

use app::ForzaPainterApp;

pub const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

fn load_app_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let standalone = args.iter().any(|a| a == "--standalone");
    let bench_target: Option<usize> = args
        .windows(2)
        .find(|w| w[0] == "--bench-frames")
        .and_then(|w| w[1].parse().ok());

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Forza Painter FH6")
        .with_inner_size([1320.0, 800.0])
        .with_min_inner_size([720.0, 480.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        vsync: true,
        multisampling: 0,
        ..Default::default()
    };

    eframe::run_native(
        "Forza Painter FH6",
        options,
        Box::new(move |cc| Ok(Box::new(ForzaPainterApp::new(cc, standalone, bench_target)))),
    )
}
