use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
pub struct Manifest {
    pub name: String,
    #[serde(default = "default_entry")]
    pub entry: String,
}

fn default_entry() -> String {
    "main.py".to_string()
}

pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub entry: String,
    pub dir: PathBuf,
}

pub fn scan(apps_dir: &Path) -> Vec<AppEntry> {
    let mut out = Vec::new();
    let Ok(read_dir) = fs::read_dir(apps_dir) else {
        return out;
    };
    for entry in read_dir.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Ok(text) = fs::read_to_string(dir.join("app.toml")) else {
            continue;
        };
        let Ok(manifest) = toml::from_str::<Manifest>(&text) else {
            eprintln!("app.toml が不正なためスキップ: {}", dir.display());
            continue;
        };
        out.push(AppEntry {
            id: entry.file_name().to_string_lossy().to_string(),
            name: manifest.name,
            entry: manifest.entry,
            dir,
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

pub fn validate_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    (2..=31).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

pub fn create_app(
    apps_dir: &Path,
    template_dir: &Path,
    id: &str,
    name: &str,
) -> Result<(), String> {
    if !validate_id(id) {
        return Err(
            "ID は英小文字で始まり、英小文字・数字・ハイフンのみの 2〜31 文字にしてください"
                .to_string(),
        );
    }
    if name.trim().is_empty() {
        return Err("表示名を入力してください".to_string());
    }
    let dest = apps_dir.join(id);
    if dest.exists() {
        return Err(format!("アプリ \"{id}\" は既に存在します"));
    }
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;

    let read_dir =
        fs::read_dir(template_dir).map_err(|e| format!("テンプレートが見つかりません: {e}"))?;
    for entry in read_dir.flatten() {
        let src = entry.path();
        if !src.is_file() {
            continue;
        }
        let text = fs::read_to_string(&src).map_err(|e| e.to_string())?;
        let rendered = text.replace("{{app_name}}", name);
        let file_name = entry.file_name().to_string_lossy().to_string();
        let out_name = file_name.strip_suffix(".tmpl").unwrap_or(&file_name);
        fs::write(dest.join(out_name), rendered).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_template(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("app.toml.tmpl"), "name = \"{{app_name}}\"\n").unwrap();
        fs::write(dir.join("main.py"), "TITLE = \"{{app_name}}\"\n").unwrap();
    }

    #[test]
    fn scan_returns_valid_apps_and_skips_broken_manifests() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path();
        fs::create_dir(apps.join("good")).unwrap();
        fs::write(apps.join("good/app.toml"), "name = \"良いアプリ\"\n").unwrap();
        fs::create_dir(apps.join("broken")).unwrap();
        fs::write(apps.join("broken/app.toml"), "name = [this is not toml").unwrap();
        fs::create_dir(apps.join("no-manifest")).unwrap();

        let found = scan(apps);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "good");
        assert_eq!(found[0].name, "良いアプリ");
        assert_eq!(found[0].entry, "main.py");
    }

    #[test]
    fn scan_of_missing_dir_is_empty() {
        assert!(scan(Path::new("Z:/does/not/exist")).is_empty());
    }

    #[test]
    fn validate_id_rules() {
        assert!(validate_id("zaiko"));
        assert!(validate_id("keihi-2026"));
        assert!(!validate_id("a"));
        assert!(!validate_id("1abc"));
        assert!(!validate_id("-abc"));
        assert!(!validate_id("ABC"));
        assert!(!validate_id("日本語"));
        assert!(!validate_id(&"a".repeat(40)));
    }

    #[test]
    fn create_app_renders_template_and_rejects_duplicates() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path().join("apps");
        let template = tmp.path().join("template");
        fs::create_dir_all(&apps).unwrap();
        make_template(&template);

        create_app(&apps, &template, "todo", "サンプルToDo").unwrap();
        let manifest = fs::read_to_string(apps.join("todo/app.toml")).unwrap();
        assert_eq!(manifest, "name = \"サンプルToDo\"\n");
        let main_py = fs::read_to_string(apps.join("todo/main.py")).unwrap();
        assert!(main_py.contains("サンプルToDo"));
        assert!(!apps.join("todo/app.toml.tmpl").exists());

        assert!(create_app(&apps, &template, "todo", "重複").is_err());
        assert!(create_app(&apps, &template, "Bad_ID", "x").is_err());
    }
}
