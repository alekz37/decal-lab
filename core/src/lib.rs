//! Native Rust core backend replacing Python modules incrementally:
//! - `paths`: app path resolution (dev checkout, portable, installed)
//! - `prefs`: atomic UI preferences load/save
//! - `gpu`: dynamic `OpenCL.dll` GPU enumeration and env overrides
//! - `geometry`: geometry JSON normalization and standard cropping
//! - `draw`: Draw Studio PNG decoding and atomic saving
//! - `presets`: INI preset discovery, parsing, and atomic writing
//! - `preprocess`: pure-Rust `luma_band` (zero OpenCV) and `crop_image_file`
//! - `subject`: deterministic Subject Focus auto-detail & pure-Rust saliency detector
//! - `workspace`: asset workspace IDs and atomic manifest helpers
//! - `native_mem`: native Win32 process memory read/write & Forza game profiles
//! - `fh6_resources`: FH6 shape catalog & vinyl polygon resource lookup
//! - `region`: Region Painter workflow state, checkpoints & crop helper
//! - `text`: multilingual Text-to-Vinyl script classification & boundary mask specs
//! - `updater`: semver parsing & self-updater state
//! - `system`: native Win32 process enumeration, admin check, and shell open
//! - `runner`: direct `decal-lab-engine.exe` runner with progress/ETA parsing

pub mod ai_seg;
pub mod draw;
pub mod fh6_resources;
pub mod geometry;
pub mod gpu;
pub mod native_mem;
pub mod paths;
pub mod prefs;
pub mod preprocess;
pub mod presets;
pub mod region;
pub mod runner;
pub mod subject;
pub mod system;
pub mod text;
pub mod updater;
pub mod workspace;
