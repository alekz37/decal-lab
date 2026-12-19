//! Direct native runner for `bin/forza-painter-engine.exe` (zero Python needed for generation).

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;

#[derive(Clone, Debug)]
pub enum RunnerEvent {
    Log(String),
    Progress { percent: f32, text: String },
    Preview(PathBuf),
    Finished { ok: bool, message: String },
}

/// Parse stdout progress line `[107/1800] ...` -> `(percent, "Generated layer 107/1800")`.
pub fn parse_progress_line(line: &str) -> Option<(f32, String)> {
    let start = line.find('[')?;
    let end = line[start..].find(']')? + start;
    let inside = &line[start + 1..end];
    let (cur_s, tot_s) = inside.split_once('/')?;
    let cur: u32 = cur_s.trim().parse().ok()?;
    let tot: u32 = tot_s.trim().parse().ok()?;
    if tot == 0 {
        return None;
    }
    let pct = (cur as f32 / tot as f32 * 100.0).clamp(0.0, 100.0);
    Some((pct, format!("Generated layer {cur}/{tot}")))
}

pub fn spawn_engine(
    engine_exe: PathBuf,
    image_path: PathBuf,
    settings_path: PathBuf,
    output_base: PathBuf,
    preview_path: PathBuf,
    cancel: Arc<AtomicBool>,
    tx: Sender<RunnerEvent>,
) -> Result<thread::JoinHandle<()>, String> {
    if !engine_exe.is_file() {
        return Err(format!("Missing engine binary: {}", engine_exe.display()));
    }
    if let Some(p) = output_base.parent() {
        std::fs::create_dir_all(p)
            .map_err(|e| format!("Failed to create output dir '{}': {e}", p.display()))?;
    }
    if let Some(p) = preview_path.parent() {
        std::fs::create_dir_all(p)
            .map_err(|e| format!("Failed to create preview dir '{}': {e}", p.display()))?;
    }

    let handle = thread::spawn(move || {
        let mut cmd = Command::new(&engine_exe);
        cmd.arg(&image_path)
            .arg("-settings")
            .arg(&settings_path)
            .arg("-output")
            .arg(&output_base)
            .arg("-preview")
            .arg(&preview_path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(RunnerEvent::Finished {
                    ok: false,
                    message: format!("Failed to spawn engine: {e}"),
                });
                return;
            }
        };

        // Always drain stderr on its own thread so a chatty OpenCL driver can never deadlock
        // the 4 KB Windows pipe while we read stdout.
        let stderr_last = Arc::new(std::sync::Mutex::new(String::new()));
        let stderr_handle = child.stderr.take().map(|stderr| {
            let tx_err = tx.clone();
            let last_err = Arc::clone(&stderr_last);
            thread::spawn(move || {
                let mut reader = BufReader::new(stderr);
                let mut buf = Vec::new();
                loop {
                    buf.clear();
                    match reader.read_until(b'\n', &mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            let line = String::from_utf8_lossy(&buf).trim_end().to_string();
                            if !line.is_empty() {
                                if let Ok(mut guard) = last_err.lock() {
                                    *guard = line.clone();
                                }
                                let _ = tx_err.send(RunnerEvent::Log(format!("[stderr] {line}")));
                            }
                        }
                    }
                }
            })
        });

        let stopped_by_cancel = AtomicBool::new(false);
        if let Some(stdout) = child.stdout.take() {
            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if cancel.load(Ordering::Relaxed) {
                            stopped_by_cancel.store(true, Ordering::Relaxed);
                            let _ = child.kill();
                            break;
                        }
                        let line = String::from_utf8_lossy(&buf).trim_end().to_string();
                        if let Some((pct, text)) = parse_progress_line(&line) {
                            let _ = tx.send(RunnerEvent::Progress { percent: pct, text });
                        }
                        if let Some(idx) = line.find("Saved preview snapshot:") {
                            let p = line[idx + "Saved preview snapshot:".len()..].trim();
                            if !p.is_empty() && Path::new(p).is_file() {
                                let _ = tx.send(RunnerEvent::Preview(PathBuf::from(p)));
                            }
                        }
                        let _ = tx.send(RunnerEvent::Log(line));
                    }
                }
            }
        }

        if let Some(h) = stderr_handle {
            let _ = h.join();
        }

        let status = child.wait();
        let cancelled = stopped_by_cancel.load(Ordering::Relaxed) || cancel.load(Ordering::Relaxed);
        let ok = !cancelled && status.map(|s| s.success()).unwrap_or(false);
        let message = if cancelled {
            "Stopped".to_string()
        } else if ok {
            "Ready".to_string()
        } else {
            let last = stderr_last
                .lock()
                .ok()
                .map(|g| g.clone())
                .unwrap_or_default();
            if last.is_empty() {
                "Engine exited with error".to_string()
            } else {
                last
            }
        };
        let _ = tx.send(RunnerEvent::Finished { ok, message });
    });

    Ok(handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_stdout_line() {
        let (pct, text) = parse_progress_line("[900/1800] Added ellipse").unwrap();
        assert!((pct - 50.0).abs() < 0.01);
        assert_eq!(text, "Generated layer 900/1800");
    }
}
