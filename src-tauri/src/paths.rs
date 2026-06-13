use std::path::PathBuf;
use tauri::{path::BaseDirectory, AppHandle, Manager};

fn override_root() -> Option<PathBuf> {
    std::env::var_os("PYNAGAYA_ROOT").map(PathBuf::from)
}

pub fn apps_dir() -> PathBuf {
    if let Some(root) = override_root() {
        return root.join("apps");
    }
    dirs::document_dir()
        .expect("Documents フォルダが見つかりません")
        .join("PyNagaya")
        .join("apps")
}

// %APPDATA% (Roaming) を使う: %LOCALAPPDATA%\PyNagaya は NSIS のインストール先で、
// アンインストール時に削除され得るためデータを置かない
pub fn data_root() -> PathBuf {
    if let Some(root) = override_root() {
        return root.join("data");
    }
    dirs::data_dir()
        .expect("AppData が見つかりません")
        .join("PyNagaya")
        .join("data")
}

pub fn data_dir(id: &str) -> PathBuf {
    data_root().join(id)
}

pub fn backups_dir() -> PathBuf {
    if let Some(root) = override_root() {
        return root.join("backups");
    }
    dirs::document_dir()
        .expect("Documents フォルダが見つかりません")
        .join("PyNagaya")
        .join("backups")
}

pub fn logs_dir() -> PathBuf {
    if let Some(root) = override_root() {
        return root.join("logs");
    }
    dirs::data_dir()
        .expect("AppData が見つかりません")
        .join("PyNagaya")
        .join("logs")
}

pub fn log_file(id: &str) -> PathBuf {
    logs_dir().join(format!("{id}.log"))
}

fn resolve_resource(app: &AppHandle, rel: &str) -> PathBuf {
    if cfg!(debug_assertions) {
        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
        if dev.exists() {
            return dev;
        }
    }
    app.path()
        .resolve(rel, BaseDirectory::Resource)
        .expect("リソースを解決できません")
}

pub fn python_exe(app: &AppHandle) -> PathBuf {
    resolve_resource(app, "resources/python/python.exe")
}

pub fn template_dir(app: &AppHandle) -> PathBuf {
    resolve_resource(app, "resources/template/nicegui-app")
}
