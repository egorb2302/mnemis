#![windows_subsystem = "windows"]
mod picker;
mod png;
#[path = "../../src/wire.rs"]
mod wire;
use serde_json::Value;
use std::{io, sync::Mutex};

#[cfg(test)]
pub fn uuid_for_test() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        ^ (std::process::id() as u128) << 64
}

struct Client {
    session: String,
    id: u64,
}
impl Client {
    fn call(&mut self, payload: Value) -> io::Result<Value> {
        self.id += 1;
        let msg = wire::packet(self.id, &self.session, payload);
        wire::send(io::stdout().lock(), &msg, wire::REQUEST)?;
        let response = wire::receive(io::stdin().lock(), wire::RESPONSE)?;
        wire::verify(&response, self.id, &self.session)?;
        Ok(response["payload"].clone())
    }
}
#[tauri::command]
fn save_png(
    window: tauri::WebviewWindow,
    request: tauri::ipc::Request<'_>,
    app: tauri::AppHandle,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Ok(wire::failure(
            "WINDOW_CLOSED",
            "Save PNG is only available from the Mnemis window",
        ));
    }
    let bytes = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes,
        _ => {
            return Ok(wire::failure(
                "PNG_INVALID",
                "Expected a binary PNG request",
            ));
        }
    };
    if let Err(message) = png::validate_png(bytes) {
        return Ok(wire::failure("PNG_INVALID", message));
    }
    let Some(owner) = tauri::Manager::get_webview_window(&app, "main").and_then(|w| w.hwnd().ok())
    else {
        return Ok(wire::failure(
            "WINDOW_CLOSED",
            "The window is closed. Reopen it from the tray.",
        ));
    };
    let path = match picker::choose_png(owner.0 as usize) {
        Ok(Some(path)) => path,
        Ok(None) => return Ok(serde_json::json!({"cancelled": true})),
        Err(message) => return Ok(wire::failure("DIALOG_FAILED", &message)),
    };
    match png::save_new_png(std::path::Path::new(&path), bytes) {
        Ok(()) => Ok(serde_json::json!({"saved": true, "bytes": bytes.len()})),
        Err(message) => Ok(wire::failure("PNG_WRITE_FAILED", &message)),
    }
}

#[tauri::command]
fn appearance(window: tauri::WebviewWindow, mode: String) -> Result<(), String> {
    let theme = match mode.as_str() {
        "light" => Some(tauri::Theme::Light),
        "dark" => Some(tauri::Theme::Dark),
        "system" => None,
        _ => return Err("Unknown theme".into()),
    };
    window.set_theme(theme).map_err(|error| error.to_string())
}
#[tauri::command]
async fn request(
    mut payload: Value,
    state: tauri::State<'_, Mutex<Client>>,
    app: tauri::AppHandle,
) -> Result<Value, String> {
    if matches!(payload["op"].as_str(), Some("reportOpen" | "reportSave")) {
        let save = payload["op"] == "reportSave";
        let Some(owner) =
            tauri::Manager::get_webview_window(&app, "main").and_then(|w| w.hwnd().ok())
        else {
            return Ok(wire::failure(
                "WINDOW_CLOSED",
                "The window is closed. Reopen it from the tray.",
            ));
        };
        match picker::choose(owner.0 as usize, save) {
            Ok(Some(file)) => payload["file"] = Value::String(file),
            Ok(None) => return Ok(serde_json::json!({"cancelled":true})),
            Err(message) => return Ok(wire::failure("DIALOG_FAILED", &message)),
        }
    }
    let mut client = match state.lock() {
        Ok(client) => client,
        Err(_) => {
            return Ok(wire::failure(
                "CONNECTION_LOST",
                "Lost connection to the recorder. Start it again.",
            ));
        }
    };
    let response = match client.call(payload) {
        Ok(response) => response,
        Err(_) => {
            return Ok(wire::failure(
                "CONNECTION_LOST",
                "Lost connection to the recorder. Start it again.",
            ));
        }
    };
    if response["accepted"] == true {
        app.exit(0)
    }
    Ok(response)
}
fn main() {
    let Ok(hello) = wire::receive(io::stdin().lock(), wire::RESPONSE) else {
        return;
    };
    let Some(session) = hello["session"].as_str() else {
        return;
    };
    if hello["requestId"] != 0 || session.len() != 32 {
        return;
    }
    tauri::Builder::default()
        .manage(Mutex::new(Client {
            session: session.to_owned(),
            id: 0,
        }))
        .invoke_handler(tauri::generate_handler![request, appearance, save_png])
        .run(tauri::generate_context!())
        .expect("Mnemis UI");
}
