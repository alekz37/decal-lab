//! Message envelope shared between the UI and the native Rust dispatcher.
//! (Python RPC bridge removed — decal-lab is now 100% native Rust.)

use serde_json::Value;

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
    #[allow(dead_code)]
    Disconnected(String),
}
