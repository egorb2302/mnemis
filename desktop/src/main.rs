#![windows_subsystem = "windows"]
mod picker;
#[path = "../../src/wire.rs"]
mod wire;
use serde_json::Value;
use std::{io, sync::Mutex};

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
async fn request(
    mut payload: Value,
    state: tauri::State<'_, Mutex<Client>>,
    app: tauri::AppHandle,
) -> Result<Value, String> {
    if matches!(payload["op"].as_str(), Some("reportOpen" | "reportSave")) {
        let save = payload["op"] == "reportSave";
        let owner = tauri::Manager::get_webview_window(&app, "main")
            .and_then(|w| w.hwnd().ok())
            .ok_or("Окно закрыто")?;
        let Some(file) = picker::choose(owner.0 as usize, save)? else {
            return Ok(serde_json::json!({"cancelled":true}));
        };
        payload["file"] = Value::String(file);
    }
    let mut client = state.lock().map_err(|_| "Нет соединения")?;
    let response = client
        .call(payload)
        .map_err(|_| "Связь с регистратором потеряна. Запусти его заново.".to_string())?;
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
        .invoke_handler(tauri::generate_handler![request])
        .run(tauri::generate_context!())
        .expect("Mnemis UI");
}
