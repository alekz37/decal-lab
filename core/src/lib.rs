//! Native Rust core backend replacing Python modules incrementally:
//! - `presets`: INI preset discovery, parsing, and atomic writing
//! - `preprocess`: pure-Rust `luma_band` (zero OpenCV) and `crop_image_file`
//! - `system`: native Win32 process enumeration, admin check, and shell open
//! - `runner`: direct `forza-painter-engine.exe` runner with progress/ETA parsing

pub mod preprocess;
pub mod presets;
pub mod runner;
pub mod system;
