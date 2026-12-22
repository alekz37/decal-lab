//! Direct native runner for `bin/decal-lab-engine.exe` (zero Python needed for generation).

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct SubjectFocusArgs {
    pub mask_path: PathBuf,
    pub subject_detail: f32,
    pub bg_detail: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunnerCommand {
    Pause,
    Resume,
    Stop,
}

#[derive(Clone, Debug)]
pub enum RunnerEvent {
    Log(String),
    Progress { percent: f32, text: String },
    Preview(PathBuf),
    PausedJson(PathBuf),
    Paused,
    Resumed,
    Finished { ok: bool, message: String },
}

#[cfg(windows)]
fn terminate_process_by_pid(pid: u32) {
    const PROCESS_TERMINATE: u32 = 0x0001;
    extern "system" {
        fn OpenProcess(access: u32, inherit_handle: i32, process_id: u32) -> isize;
        fn TerminateProcess(process: isize, exit_code: u32) -> i32;
        fn CloseHandle(handle: isize) -> i32;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle != 0 {
            let _ = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
        }
    }
}

#[cfg(not(windows))]
fn terminate_process_by_pid(_pid: u32) {}

/// Parse stdout progress line `[107/1800] ...` -> `(cur, tot, percent)`.
pub fn parse_progress_counts(line: &str) -> Option<(u32, u32, f32)> {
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
    Some((cur, tot, pct))
}

/// Parse stdout progress line `[107/1800] ...` -> `(percent, "Generated layer 107/1800")`.
pub fn parse_progress_line(line: &str) -> Option<(f32, String)> {
    let (cur, tot, pct) = parse_progress_counts(line)?;
    Some((pct, format!("Generated layer {cur}/{tot}")))
}

/// Format remaining duration compactly: `12s`, `2m 15s`, `1h 05m`.
pub fn format_remaining(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    }
}

#[cfg(windows)]
fn format_eta_clock(rem_secs: u64) -> Option<String> {
    #[repr(C)]
    struct SystemTimeWin {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
    }
    let mut st = SystemTimeWin {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe { GetLocalTime(&mut st) };
    let now_secs = st.hour as u64 * 3600 + st.minute as u64 * 60 + st.second as u64;
    let total_secs = now_secs + rem_secs;
    let days = total_secs / 86_400;
    let eta_secs = total_secs % 86_400;
    if days > 0 {
        Some(format!(
            "{:02}:{:02}:{:02} (+{days}d)",
            eta_secs / 3600,
            (eta_secs % 3600) / 60,
            eta_secs % 60
        ))
    } else {
        Some(format!(
            "{:02}:{:02}:{:02}",
            eta_secs / 3600,
            (eta_secs % 3600) / 60,
            eta_secs % 60
        ))
    }
}

#[cfg(not(windows))]
fn format_eta_clock(_rem_secs: u64) -> Option<String> {
    None
}

/// Format compact progress text with optional real-time remaining duration and wall-clock ETA.
pub fn format_progress_with_eta(cur: u32, tot: u32, rem_secs: Option<u64>) -> String {
    if cur >= tot {
        return format!("Generated layer {cur}/{tot}");
    }
    match rem_secs {
        Some(rem) => {
            let rem_str = format_remaining(rem);
            if let Some(clock) = format_eta_clock(rem) {
                format!("Generated layer {cur}/{tot} · {rem_str} left · ETA {clock}")
            } else {
                format!("Generated layer {cur}/{tot} · {rem_str} left")
            }
        }
        None => format!("Generated layer {cur}/{tot}"),
    }
}

pub fn build_engine_args(
    image_path: &Path,
    settings_path: &Path,
    output_base: &Path,
    preview_path: &Path,
    subject_focus: Option<&SubjectFocusArgs>,
    backend: Option<&str>,
) -> Vec<std::ffi::OsString> {
    let mut args = vec![
        image_path.as_os_str().to_os_string(),
        "-settings".into(),
        settings_path.as_os_str().to_os_string(),
        "-output".into(),
        output_base.as_os_str().to_os_string(),
        "-preview".into(),
        preview_path.as_os_str().to_os_string(),
    ];
    if let Some(be) = backend.map(str::trim).filter(|s| !s.is_empty()) {
        let norm = be.to_ascii_lowercase();
        if matches!(norm.as_str(), "auto" | "opencl" | "cuda") {
            args.push("-backend".into());
            args.push(norm.into());
        }
    }
    if let Some(sf) = subject_focus {
        if sf.mask_path.is_file() {
            let sd = if sf.subject_detail.is_finite() { sf.subject_detail } else { 2.00 };
            let bd = if sf.bg_detail.is_finite() { sf.bg_detail } else { 0.55 };
            args.push("-subject-mask".into());
            args.push(sf.mask_path.as_os_str().to_os_string());
            args.push("-subject-detail".into());
            args.push(format!("{:.2}", sd.clamp(0.50, 4.00)).into());
            args.push("-bg-detail".into());
            args.push(format!("{:.2}", bd.clamp(0.20, 1.50)).into());
        }
    }
    args
}

pub fn spawn_engine(
    engine_exe: PathBuf,
    image_path: PathBuf,
    settings_path: PathBuf,
    output_base: PathBuf,
    preview_path: PathBuf,
    subject_focus: Option<SubjectFocusArgs>,
    backend: Option<String>,
    env_overrides: std::collections::HashMap<String, String>,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    cmd_rx: Receiver<RunnerCommand>,
    tx: Sender<RunnerEvent>,
) -> Result<thread::JoinHandle<()>, String> {
    if !engine_exe.is_file() {
        return Err(format!("Missing engine binary: {}", engine_exe.display()));
    }
    if let Some(p) = output_base.parent() {
        if !p.as_os_str().is_empty() {
            std::fs::create_dir_all(p)
                .map_err(|e| format!("Failed to create output dir '{}': {e}", p.display()))?;
        }
    }
    if let Some(p) = preview_path.parent() {
        if !p.as_os_str().is_empty() {
            std::fs::create_dir_all(p)
                .map_err(|e| format!("Failed to create preview dir '{}': {e}", p.display()))?;
        }
    }

    let handle = thread::spawn(move || {
        let mut cmd = Command::new(&engine_exe);
        let cli_args = build_engine_args(
            &image_path,
            &settings_path,
            &output_base,
            &preview_path,
            subject_focus.as_ref(),
            backend.as_deref(),
        );
        cmd.args(cli_args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if !env_overrides.is_empty() {
            cmd.envs(&env_overrides);
        }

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

        let child_pid = child.id();
        let child_exited = Arc::new(AtomicBool::new(false));
        let stopped_by_cancel = Arc::new(AtomicBool::new(false));
        let mut child_stdin = child.stdin.take();
        {
            let cancel_ctl = Arc::clone(&cancel);
            let pause_ctl = Arc::clone(&pause);
            let exited_ctl = Arc::clone(&child_exited);
            let stopped_ctl = Arc::clone(&stopped_by_cancel);
            thread::spawn(move || {
                while let Ok(cmd) = cmd_rx.recv() {
                    if exited_ctl.load(Ordering::SeqCst) {
                        break;
                    }
                    match cmd {
                        RunnerCommand::Pause => {
                            pause_ctl.store(true, Ordering::SeqCst);
                            if let Some(ref mut sin) = child_stdin {
                                let _ = sin.write_all(b"pause\n");
                                let _ = sin.flush();
                            }
                        }
                        RunnerCommand::Resume => {
                            pause_ctl.store(false, Ordering::SeqCst);
                            if let Some(ref mut sin) = child_stdin {
                                let _ = sin.write_all(b"resume\n");
                                let _ = sin.flush();
                            }
                        }
                        RunnerCommand::Stop => {
                            stopped_ctl.store(true, Ordering::SeqCst);
                            cancel_ctl.store(true, Ordering::SeqCst);
                            pause_ctl.store(false, Ordering::SeqCst);
                            if let Some(ref mut sin) = child_stdin {
                                let _ = sin.write_all(b"resume\n");
                                let _ = sin.flush();
                            }
                            if !exited_ctl.load(Ordering::SeqCst) {
                                terminate_process_by_pid(child_pid);
                            }
                            break;
                        }
                    }
                }
            });
        }

        if let Some(stdout) = child.stdout.take() {
            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();
            let mut first_layer: Option<(u32, Instant)> = None;
            let mut paused_total = Duration::ZERO;
            let mut pause_started: Option<Instant> = None;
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
                        if let Some(p) = line.strip_prefix("[paused_json]") {
                            let p = p.trim();
                            if !p.is_empty() && Path::new(p).is_file() {
                                let _ = tx.send(RunnerEvent::PausedJson(PathBuf::from(p)));
                            }
                        } else if line.starts_with("[paused]") {
                            if pause_started.is_none() {
                                pause_started = Some(Instant::now());
                            }
                            let _ = tx.send(RunnerEvent::Paused);
                        } else if line.starts_with("[resumed]") {
                            if let Some(ps) = pause_started.take() {
                                paused_total += ps.elapsed();
                            }
                            let _ = tx.send(RunnerEvent::Resumed);
                        }
                        if let Some((cur, tot, pct)) = parse_progress_counts(&line) {
                            let (start_cur, start_t) = *first_layer.get_or_insert((cur, Instant::now()));
                            let done = cur.saturating_sub(start_cur);
                            let left = tot.saturating_sub(cur);
                            let active_pause = pause_started.map(|p| p.elapsed()).unwrap_or(Duration::ZERO);
                            let elapsed = start_t
                                .elapsed()
                                .saturating_sub(paused_total + active_pause)
                                .as_secs_f64();
                            let rem_secs = if done >= 2 && left > 0 && elapsed >= 0.05 {
                                let secs_per_layer = elapsed / done as f64;
                                Some((secs_per_layer * left as f64).round().max(0.0) as u64)
                            } else {
                                None
                            };
                            let text = format_progress_with_eta(cur, tot, rem_secs);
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
        child_exited.store(true, Ordering::SeqCst);
        pause.store(false, Ordering::SeqCst);
        let cancelled = stopped_by_cancel.load(Ordering::Relaxed) || cancel.load(Ordering::Relaxed);
        if cancelled {
            let mut pause_os = output_base.as_os_str().to_os_string();
            pause_os.push(".pause.json");
            let pause_json = PathBuf::from(pause_os);
            if pause_json.is_file() {
                if let Err(e) = std::fs::remove_file(&pause_json) {
                    let _ = tx.send(RunnerEvent::Log(format!("[warn] Failed to remove pause file: {e}")));
                }
            }
        }
        let ok = !cancelled && status.map(|s| s.success()).unwrap_or(false);
        let message = if cancelled {
            "Stopped".to_string()
        } else if ok {
            "Ready".to_string()
        } else {
            let last = stderr_last
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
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
        assert_eq!(format_remaining(42), "42s");
        assert_eq!(format_remaining(135), "2m 15s");
        assert_eq!(format_remaining(3900), "1h 05m");
        assert_eq!(format_progress_with_eta(1800, 1800, Some(0)), "Generated layer 1800/1800");
        let with_eta = format_progress_with_eta(450, 1800, Some(90));
        assert!(with_eta.starts_with("Generated layer 450/1800 · 1m 30s left"));
    }

    #[test]
    fn builds_engine_args_with_subject_focus_flags() {
        let tmp = std::env::temp_dir().join("decal_lab_test_mask_flag.png");
        std::fs::write(&tmp, b"png").unwrap();
        let sf = SubjectFocusArgs {
            mask_path: tmp.clone(),
            subject_detail: 3.5,
            bg_detail: 0.2,
        };
        let args: Vec<String> = build_engine_args(
            Path::new("img.jpg"),
            Path::new("s.ini"),
            Path::new("out"),
            Path::new("prev.png"),
            Some(&sf),
            Some("auto"),
        )
        .into_iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
        let _ = std::fs::remove_file(&tmp);
        assert!(args.contains(&"-subject-mask".to_string()));
        assert!(args.contains(&"-subject-detail".to_string()));
        assert!(args.contains(&"3.50".to_string()));
        assert!(args.contains(&"-bg-detail".to_string()));
        assert!(args.contains(&"0.20".to_string()));
    }
}
