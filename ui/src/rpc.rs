use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Debug)]
pub enum BackendMsg {
    Response {
        id: u64,
        ok: bool,
        result: Value,
        error: Option<String>,
    },
    Event {
        event: String,
        payload: Value,
    },
    Disconnected(String),
}

pub struct RpcClient {
    stdin: ChildStdin,
    child: Child,
    rx: Receiver<BackendMsg>,
    next_id: u64,
}

fn find_python_and_server() -> Option<(PathBuf, PathBuf, PathBuf)> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent();
        for _ in 0..4 {
            if let Some(d) = dir {
                roots.push(d.to_path_buf());
                dir = d.parent();
            }
        }
    }

    for root in roots {
        let server = root.join("src").join("ui_bridge").join("rpc_server.py");
        if server.is_file() {
            let venv_py = root.join(".venv").join("Scripts").join("python.exe");
            let python = if venv_py.is_file() {
                venv_py
            } else {
                PathBuf::from("python")
            };
            return Some((python, server, root));
        }
    }
    None
}

impl RpcClient {
    pub fn spawn(ctx: egui::Context) -> Result<Self, String> {
        let (python, server, root) = find_python_and_server()
            .ok_or_else(|| "Could not find src/ui_bridge/rpc_server.py".to_string())?;

        let mut cmd = Command::new(&python);
        cmd.arg("-u")
            .arg("-X")
            .arg("utf8")
            .arg(&server)
            .current_dir(&root)
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn Python bridge ({}): {e}", python.display()))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Failed to open Python bridge stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Failed to open Python bridge stdout".to_string())?;

        let (tx, rx): (Sender<BackendMsg>, Receiver<BackendMsg>) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut buf: Vec<u8> = Vec::new();
            loop {
                buf.clear();
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) => break,
                    Ok(_) => {
                        let text = String::from_utf8_lossy(&buf).into_owned();
                        let trimmed = text.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
                            continue;
                        };
                        match val.get("type").and_then(|v| v.as_str()) {
                            Some("response") => {
                                let id = val.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                                let ok = val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                                let result = val.get("result").cloned().unwrap_or(Value::Null);
                                let error =
                                    val.get("error").and_then(|v| v.as_str()).map(str::to_string);
                                let _ = tx.send(BackendMsg::Response {
                                    id,
                                    ok,
                                    result,
                                    error,
                                });
                            }
                            Some("event") => {
                                let event = val
                                    .get("event")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let payload = val.get("payload").cloned().unwrap_or(Value::Null);
                                let _ = tx.send(BackendMsg::Event { event, payload });
                            }
                            _ => {}
                        }
                        ctx.request_repaint();
                    }
                    Err(e) => {
                        let _ = tx.send(BackendMsg::Disconnected(e.to_string()));
                        ctx.request_repaint();
                        return;
                    }
                }
            }
            let _ = tx.send(BackendMsg::Disconnected("Bridge stdout closed".to_string()));
            ctx.request_repaint();
        });

        Ok(Self {
            stdin,
            child,
            rx,
            next_id: 1,
        })
    }

    pub fn call(&mut self, method: &str, args: Value) -> Result<u64, String> {
        let id = self.next_id;
        self.next_id += 1;
        let payload = json!({
            "id": id,
            "method": method,
            "args": args,
        });
        let line = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
        writeln!(self.stdin, "{line}").map_err(|e| e.to_string())?;
        self.stdin.flush().map_err(|e| e.to_string())?;
        Ok(id)
    }

    pub fn try_recv(&self) -> Option<BackendMsg> {
        self.rx.try_recv().ok()
    }
}

impl Drop for RpcClient {
    fn drop(&mut self) {
        let _ = writeln!(
            self.stdin,
            "{}",
            json!({"id": 0, "method": "shutdown", "args": []})
        );
        let _ = self.stdin.flush();
        // Give the bridge a short grace period to stop its workers cleanly.
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(2500);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) if std::time::Instant::now() < deadline => {
                    thread::sleep(std::time::Duration::from_millis(25));
                }
                _ => break,
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
