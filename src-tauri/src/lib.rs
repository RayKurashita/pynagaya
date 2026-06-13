mod paths;
mod process;
mod prompt;
mod registry;

use process::AppState;
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_clipboard_manager::ClipboardExt;

#[derive(Serialize)]
struct AppInfo {
    id: String,
    name: String,
    status: String,
    port: Option<u16>,
    pid: Option<u32>,
    error: Option<String>,
}

#[tauri::command]
fn list_apps(state: State<'_, AppState>) -> Vec<AppInfo> {
    let entries = registry::scan(&paths::apps_dir());
    let mut running = state.running.lock().unwrap();
    let mut errors = state.errors.lock().unwrap();
    let mut infos = Vec::new();
    for entry in entries {
        let mut status = "stopped";
        let mut port = None;
        let mut pid = None;
        let exited = match running.get_mut(&entry.id) {
            Some(app) => match app.child.try_wait() {
                Ok(Some(exit)) => {
                    errors.insert(
                        entry.id.clone(),
                        format!(
                            "アプリが終了しました (exit code: {})。ログを確認してください",
                            exit.code().map_or("不明".to_string(), |c| c.to_string())
                        ),
                    );
                    true
                }
                _ => {
                    port = Some(app.port);
                    pid = Some(app.child.id());
                    status = if process::port_open(app.port) {
                        "running"
                    } else {
                        "starting"
                    };
                    false
                }
            },
            None => false,
        };
        if exited {
            running.remove(&entry.id);
        }
        let error = errors.get(&entry.id).cloned();
        if error.is_some() && status == "stopped" {
            status = "error";
        }
        infos.push(AppInfo {
            id: entry.id,
            name: entry.name,
            status: status.to_string(),
            port,
            pid,
            error,
        });
    }
    infos
}

fn ensure_running(app: &AppHandle, state: &AppState, id: &str) -> Result<u16, String> {
    {
        let mut running = state.running.lock().unwrap();
        if let Some(r) = running.get_mut(id) {
            if r.child.try_wait().ok().flatten().is_none() {
                return Ok(r.port);
            }
            running.remove(id);
        }
    }
    let entry = registry::scan(&paths::apps_dir())
        .into_iter()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("アプリ \"{id}\" が見つかりません"))?;
    let port = process::free_port()?;
    let child = process::spawn_app(
        &paths::python_exe(app),
        &entry.dir,
        &entry.entry,
        id,
        port,
        &paths::data_dir(id),
        &paths::log_file(id),
    )?;
    state.errors.lock().unwrap().remove(id);
    state
        .running
        .lock()
        .unwrap()
        .insert(id.to_string(), process::RunningApp { child, port });
    Ok(port)
}

#[tauri::command]
async fn open_app(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    if !registry::validate_id(&id) {
        return Err("不正なIDです".to_string());
    }
    let port = ensure_running(&app, &state, &id)?;
    if let Err(e) = process::wait_until_ready(&state, &id, port, Duration::from_secs(30)) {
        let tail = process::read_log_tail(&paths::log_file(&id), 20);
        let msg = if tail.is_empty() {
            e
        } else {
            format!("{e}\n--- ログ末尾 ---\n{tail}")
        };
        state.errors.lock().unwrap().insert(id.clone(), msg.clone());
        return Err(msg);
    }
    let label = format!("app-{id}");
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.set_focus();
        return Ok(());
    }
    let name = registry::scan(&paths::apps_dir())
        .into_iter()
        .find(|e| e.id == id)
        .map(|e| e.name)
        .unwrap_or_else(|| id.clone());
    let url: tauri::Url = format!("http://127.0.0.1:{port}/")
        .parse()
        .map_err(|e| format!("URL エラー: {e}"))?;
    WebviewWindowBuilder::new(&app, label, WebviewUrl::External(url))
        .title(name)
        .inner_size(1100.0, 750.0)
        .build()
        .map_err(|e| format!("ウィンドウを開けませんでした: {e}"))?;
    Ok(())
}

#[tauri::command]
fn stop_app(app: AppHandle, state: State<'_, AppState>, id: String) {
    {
        let mut running = state.running.lock().unwrap();
        if let Some(mut r) = running.remove(&id) {
            process::kill_tree(r.child.id());
            let _ = r.child.wait();
        }
    }
    state.errors.lock().unwrap().remove(&id);
    if let Some(window) = app.get_webview_window(&format!("app-{id}")) {
        let _ = window.close();
    }
}

#[tauri::command]
fn create_app(app: AppHandle, id: String, name: String) -> Result<(), String> {
    registry::create_app(&paths::apps_dir(), &paths::template_dir(&app), &id, &name)
}

#[tauri::command]
fn import_app(id: String, name: String, content: String) -> Result<(), String> {
    registry::import_app(&paths::apps_dir(), &id, &name, &content)
}

#[tauri::command]
fn update_app(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    content: String,
) -> Result<(), String> {
    if !registry::validate_id(&id) {
        return Err("不正なIDです".to_string());
    }
    stop_app(app, state, id.clone());
    registry::update_app(&paths::apps_dir(), &id, &content)
}

#[tauri::command]
fn copy_new_app_prompt(app: AppHandle) -> Result<(), String> {
    let text = prompt::new_app_prompt(&app);
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
fn copy_app_prompt(app: AppHandle, id: String) -> Result<(), String> {
    if !registry::validate_id(&id) {
        return Err("不正なIDです".to_string());
    }
    let text = prompt::app_prompt(&app, &id)?;
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_app(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    delete_data: bool,
) -> Result<(), String> {
    if !registry::validate_id(&id) {
        return Err("不正なIDです".to_string());
    }
    let dir = paths::apps_dir().join(&id);
    if !dir.is_dir() {
        return Err(format!("アプリ \"{id}\" が見つかりません"));
    }
    stop_app(app, state, id.clone());
    std::fs::remove_dir_all(&dir).map_err(|e| format!("削除に失敗しました: {e}"))?;
    if delete_data {
        let _ = std::fs::remove_dir_all(paths::data_dir(&id));
        let _ = std::fs::remove_file(paths::log_file(&id));
    }
    Ok(())
}

#[tauri::command]
fn read_log(id: String, max_lines: usize) -> Result<String, String> {
    if !registry::validate_id(&id) {
        return Err("不正なIDです".to_string());
    }
    Ok(process::read_log_tail(&paths::log_file(&id), max_lines))
}

#[tauri::command]
fn open_folder(target: String, id: Option<String>) -> Result<(), String> {
    if let Some(ref i) = id {
        if !registry::validate_id(i) {
            return Err("不正なIDです".to_string());
        }
    }
    let path = match target.as_str() {
        "code" => id.map_or(paths::apps_dir(), |i| paths::apps_dir().join(i)),
        "data" => id.map_or(paths::data_root(), |i| paths::data_dir(&i)),
        _ => return Err("不明なターゲットです".to_string()),
    };
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe")
        .arg(&path)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            list_apps,
            open_app,
            stop_app,
            create_app,
            import_app,
            update_app,
            delete_app,
            copy_text,
            copy_new_app_prompt,
            copy_app_prompt,
            read_log,
            open_folder
        ])
        .setup(|app| {
            std::fs::create_dir_all(paths::apps_dir())?;
            std::fs::create_dir_all(paths::data_root())?;
            std::fs::create_dir_all(paths::logs_dir())?;
            if registry::scan(&paths::apps_dir()).is_empty() {
                if let Err(e) = registry::create_app(
                    &paths::apps_dir(),
                    &paths::template_dir(app.handle()),
                    "sample-todo",
                    "サンプルToDo",
                ) {
                    eprintln!("サンプルアプリの生成に失敗: {e}");
                }
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            process::kill_all(app_handle.state::<AppState>().inner());
        }
    });
}
