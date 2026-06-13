use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct RunningApp {
    pub child: Child,
    pub port: u16,
}

#[derive(Default)]
pub struct AppState {
    pub running: Mutex<HashMap<String, RunningApp>>,
    pub errors: Mutex<HashMap<String, String>>,
}

pub fn free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    Ok(port)
}

pub fn port_open(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok()
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_app(
    python: &Path,
    app_dir: &Path,
    entry: &str,
    id: &str,
    port: u16,
    data_dir: &Path,
    log_path: &Path,
) -> Result<Child, String> {
    std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .map_err(|e| e.to_string())?;
    let _ = writeln!(log, "===== start {} (port {port}) =====", chrono_now_like());
    let log_err = log.try_clone().map_err(|e| e.to_string())?;

    Command::new(python)
        .arg(entry)
        .current_dir(app_dir)
        .env("APP_PORT", port.to_string())
        .env("APP_DATA_DIR", data_dir)
        .env("APP_ID", id)
        .env("PYTHONUTF8", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("起動に失敗しました: {e}"))
}

fn chrono_now_like() -> String {
    // 依存追加を避けて epoch 秒で記録する
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("epoch={secs}")
}

/// 同梱 Python でスクリプト片を実行し stdout を返す（プロンプト生成用の短時間処理）
pub fn run_python(python: &Path, code: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(python)
        .arg("-c")
        .arg(code)
        .args(args)
        .env("PYTHONUTF8", "1")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn kill_tree(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

pub fn kill_all(state: &AppState) {
    let mut running = state.running.lock().unwrap();
    for (_, app) in running.iter_mut() {
        kill_tree(app.child.id());
        let _ = app.child.wait();
    }
    running.clear();
}

/// ポートが応答するまで待つ。途中でプロセスが死んだらエラー。
/// ロックは毎イテレーションで取り直し、他コマンドをブロックしない。
pub fn wait_until_ready(
    state: &AppState,
    id: &str,
    port: u16,
    timeout: Duration,
) -> Result<(), String> {
    let started = Instant::now();
    loop {
        {
            let mut running = state.running.lock().unwrap();
            match running.get_mut(id) {
                None => return Err("起動が中断されました".to_string()),
                Some(app) => {
                    if let Ok(Some(status)) = app.child.try_wait() {
                        running.remove(id);
                        return Err(format!(
                            "アプリが起動直後に終了しました (exit code: {})",
                            status.code().map_or("不明".to_string(), |c| c.to_string())
                        ));
                    }
                }
            }
        }
        if port_open(port) {
            return Ok(());
        }
        if started.elapsed() > timeout {
            return Err("起動がタイムアウトしました（30秒）".to_string());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

pub fn read_log_tail(log_path: &Path, max_lines: usize) -> String {
    let Ok(bytes) = std::fs::read(log_path) else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_port_is_bindable() {
        let port = free_port().unwrap();
        assert!(port > 0);
        TcpListener::bind(("127.0.0.1", port)).unwrap();
    }

    #[test]
    fn port_open_detects_listener() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(port_open(port));
        drop(listener);
        assert!(!port_open(port));
    }

    #[test]
    fn kill_tree_terminates_spawned_process() {
        let mut child = Command::new("cmd")
            .args(["/c", "ping -n 60 127.0.0.1 > nul"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        assert!(child.try_wait().unwrap().is_none());
        kill_tree(child.id());
        let status = child.wait().unwrap();
        assert!(!status.success());
    }

    #[test]
    fn read_log_tail_returns_last_lines() {
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("a.log");
        std::fs::write(&log, "1\n2\n3\n4\n5\n").unwrap();
        assert_eq!(read_log_tail(&log, 2), "4\n5");
        assert_eq!(read_log_tail(&log, 100), "1\n2\n3\n4\n5");
        assert_eq!(read_log_tail(tmp.path().join("none.log").as_path(), 5), "");
    }
}
