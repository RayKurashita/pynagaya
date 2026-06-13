use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
pub struct Manifest {
    pub name: String,
    #[serde(default = "default_entry")]
    pub entry: String,
    /// 指定すると毎回このポートで起動する（未指定なら空きポートを動的割当）
    #[serde(default)]
    pub port: Option<u16>,
}

fn default_entry() -> String {
    "main.py".to_string()
}

pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub entry: String,
    pub port: Option<u16>,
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
            port: manifest.port,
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

/// `# === <ファイル名> ===` の区切り行で複数ファイルに分割する。
/// 区切りが 1 つもなければ全体を main.py として扱う。
/// ファイル名として有効でない区切り風の行（`# === 設定 ===` 等の見出しコメント）は本文として扱う。
pub fn parse_bundle(text: &str) -> Result<Vec<(String, String)>, String> {
    fn valid_filename(name: &str) -> bool {
        !name.is_empty()
            && name.len() <= 64
            && name.contains('.')
            && name
                .bytes()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric())
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'_' || c == b'-')
            && !name.contains("..")
    }

    fn separator_name(line: &str) -> Option<&str> {
        line.trim()
            .strip_prefix("# ===")
            .and_then(|rest| rest.strip_suffix("==="))
            .map(str::trim)
            .filter(|name| valid_filename(name))
    }

    // Markdown のコードフェンス（``` / ```python）は除去してから解釈する
    let text: String = text
        .lines()
        .filter(|l| !l.trim_start().starts_with("```"))
        .collect::<Vec<_>>()
        .join("\n");
    let text = text.as_str();

    if text.trim().is_empty() {
        return Err("コードが空です".to_string());
    }
    // 区切り行が 1 つもなければ全体を main.py として扱う
    if !text.lines().any(|l| separator_name(l).is_some()) {
        return Ok(vec![("main.py".to_string(), text.trim().to_string())]);
    }

    // 最初の区切りより前（AI の説明文など）は捨てる
    let mut files: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, Vec<&str>)> = None;
    for line in text.lines() {
        if let Some(name) = separator_name(line) {
            if let Some((prev_name, lines)) = current.take() {
                files.push((prev_name, lines.join("\n")));
            }
            current = Some((name.to_string(), Vec::new()));
        } else if let Some((_, lines)) = current.as_mut() {
            lines.push(line);
        }
    }
    if let Some((prev_name, lines)) = current.take() {
        files.push((prev_name, lines.join("\n")));
    }
    Ok(files)
}

/// 貼り付けられたテキストからアプリを作成する。
/// app.toml が含まれていなければ表示名から生成する。
pub fn import_app(apps_dir: &Path, id: &str, name: &str, content: &str) -> Result<(), String> {
    if !validate_id(id) {
        return Err(
            "ID は英小文字で始まり、英小文字・数字・ハイフンのみの 2〜31 文字にしてください"
                .to_string(),
        );
    }
    let dest = apps_dir.join(id);
    if dest.exists() {
        return Err(format!("アプリ \"{id}\" は既に存在します"));
    }
    let mut files = parse_bundle(content)?;
    if !files.iter().any(|(n, _)| n == "main.py") {
        return Err(
            "main.py がありません（区切り行 `# === main.py ===` を確認してください）".to_string(),
        );
    }
    if !files.iter().any(|(n, _)| n == "app.toml") {
        if name.trim().is_empty() {
            return Err("app.toml が含まれていないため、表示名を入力してください".to_string());
        }
        let escaped = name.trim().replace('\\', "\\\\").replace('"', "\\\"");
        files.push(("app.toml".to_string(), format!("name = \"{escaped}\"\n")));
    }
    // 貼り付けられた app.toml が不正だと一覧に出ず詰むので先に検証する
    if let Some((_, toml_text)) = files.iter().find(|(n, _)| n == "app.toml") {
        toml::from_str::<Manifest>(toml_text).map_err(|e| format!("app.toml が不正です: {e}"))?;
    }
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    for (file_name, body) in &files {
        let mut body = body.trim_start_matches('\n').to_string();
        if !body.ends_with('\n') {
            body.push('\n');
        }
        fs::write(dest.join(file_name), body).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// 既存アプリに貼り付け内容を上書き反映する。含まれているファイルだけ更新する。
pub fn update_app(apps_dir: &Path, id: &str, content: &str) -> Result<(), String> {
    let dest = apps_dir.join(id);
    if !dest.is_dir() {
        return Err(format!("アプリ \"{id}\" が見つかりません"));
    }
    let files = parse_bundle(content)?;
    if let Some((_, toml_text)) = files.iter().find(|(n, _)| n == "app.toml") {
        toml::from_str::<Manifest>(toml_text).map_err(|e| format!("app.toml が不正です: {e}"))?;
    }
    for (file_name, body) in &files {
        let mut body = body.trim_start_matches('\n').to_string();
        if !body.ends_with('\n') {
            body.push('\n');
        }
        fs::write(dest.join(file_name), body).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// app.toml の name と固定 port を書き換える（entry 等の他のキーは保持）。
/// port が None のときは固定ポート指定を削除し、動的割当に戻す。
pub fn set_app_settings(
    apps_dir: &Path,
    id: &str,
    name: &str,
    port: Option<u16>,
) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("表示名を入力してください".to_string());
    }
    if let Some(p) = port {
        if p < 1024 {
            return Err("ポートは 1024〜65535 で指定してください".to_string());
        }
    }
    let path = apps_dir.join(id).join("app.toml");
    let text =
        fs::read_to_string(&path).map_err(|_| format!("アプリ \"{id}\" が見つかりません"))?;
    let mut table: toml::Table = text
        .parse()
        .map_err(|e| format!("app.toml が不正です: {e}"))?;
    table.insert(
        "name".to_string(),
        toml::Value::String(name.trim().to_string()),
    );
    match port {
        Some(p) => {
            table.insert("port".to_string(), toml::Value::Integer(p as i64));
        }
        None => {
            table.remove("port");
        }
    }
    let out = toml::to_string(&table).map_err(|e| e.to_string())?;
    fs::write(&path, out).map_err(|e| e.to_string())
}

pub fn copy_dir(src: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let read_dir = fs::read_dir(src).map_err(|e| e.to_string())?;
    for entry in read_dir.flatten() {
        let from = entry.path();
        let to = dest.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// コードを丸ごとコピーして別 ID のアプリにする。データはコピーしない。
pub fn duplicate_app(
    apps_dir: &Path,
    src_id: &str,
    new_id: &str,
    new_name: &str,
) -> Result<(), String> {
    if !validate_id(new_id) {
        return Err(
            "ID は英小文字で始まり、英小文字・数字・ハイフンのみの 2〜31 文字にしてください"
                .to_string(),
        );
    }
    let src = apps_dir.join(src_id);
    if !src.is_dir() {
        return Err(format!("アプリ \"{src_id}\" が見つかりません"));
    }
    let dest = apps_dir.join(new_id);
    if dest.exists() {
        return Err(format!("アプリ \"{new_id}\" は既に存在します"));
    }
    copy_dir(&src, &dest)?;
    // 複製先は固定ポートを引き継がない（同一ポート衝突を避ける）
    set_app_settings(apps_dir, new_id, new_name, None)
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
    fn parse_bundle_splits_files_and_skips_preamble_and_fences() {
        let text = "説明文です。\n```python\n# === app.toml ===\nname = \"経費\"\n# === main.py ===\nprint(1)\nprint(2)\n# === db.py ===\nimport sqlite3\n```\n";
        let files = parse_bundle(text).unwrap();
        assert_eq!(files.len(), 3);
        assert_eq!(files[0], ("app.toml".into(), "name = \"経費\"".into()));
        assert_eq!(files[1], ("main.py".into(), "print(1)\nprint(2)".into()));
        assert_eq!(files[2].0, "db.py");
    }

    #[test]
    fn parse_bundle_without_separator_is_single_main_py() {
        let files = parse_bundle("from nicegui import ui\nui.run()\n").unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, "main.py");
        assert!(files[0].1.contains("ui.run()"));
    }

    #[test]
    fn parse_bundle_treats_invalid_separator_as_content() {
        // 不正なファイル名や見出しコメントは区切りでなく本文として扱う
        let files = parse_bundle("# === ../evil.py ===\nx = 1\n").unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, "main.py");
        assert!(files[0].1.contains("../evil.py"));

        assert_eq!(
            parse_bundle("# === sub/dir.py ===\nx = 1\n").unwrap()[0].0,
            "main.py"
        );

        let text = "# === main.py ===\n# === 設定 ===\nx = 1\n# === note ===\ny = 2\n";
        let files = parse_bundle(text).unwrap();
        assert_eq!(files.len(), 1);
        assert!(files[0].1.contains("# === 設定 ==="));
        assert!(files[0].1.contains("# === note ==="));

        assert!(parse_bundle("   \n").is_err());
    }

    #[test]
    fn set_app_settings_updates_name_and_port_preserving_other_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path();
        fs::create_dir(apps.join("todo")).unwrap();
        fs::write(
            apps.join("todo/app.toml"),
            "name = \"旧名\"\nentry = \"run.py\"\n",
        )
        .unwrap();

        // 名前変更＋固定ポート設定（entry は保持）
        set_app_settings(apps, "todo", "新しい名前", Some(8123)).unwrap();
        let m: Manifest =
            toml::from_str(&fs::read_to_string(apps.join("todo/app.toml")).unwrap()).unwrap();
        assert_eq!(m.name, "新しい名前");
        assert_eq!(m.entry, "run.py");
        assert_eq!(m.port, Some(8123));

        // None で固定ポート解除（動的割当に戻る）
        set_app_settings(apps, "todo", "新しい名前", None).unwrap();
        let m: Manifest =
            toml::from_str(&fs::read_to_string(apps.join("todo/app.toml")).unwrap()).unwrap();
        assert_eq!(m.port, None);
        assert_eq!(m.entry, "run.py");

        assert!(set_app_settings(apps, "todo", "  ", None).is_err());
        assert!(set_app_settings(apps, "todo", "x", Some(80)).is_err());
        assert!(set_app_settings(apps, "nai-app", "x", None).is_err());
    }

    #[test]
    fn duplicate_app_copies_code_with_new_name() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path();
        import_app(apps, "keihi", "経費", "x = 1\n").unwrap();

        duplicate_app(apps, "keihi", "keihi-v2", "経費v2").unwrap();
        assert_eq!(
            fs::read_to_string(apps.join("keihi-v2/main.py")).unwrap(),
            "x = 1\n"
        );
        let m: Manifest =
            toml::from_str(&fs::read_to_string(apps.join("keihi-v2/app.toml")).unwrap()).unwrap();
        assert_eq!(m.name, "経費v2");

        assert!(duplicate_app(apps, "keihi", "keihi", "重複").is_err());
        assert!(duplicate_app(apps, "nai-app", "abc", "x").is_err());
        assert!(duplicate_app(apps, "keihi", "Bad_ID", "x").is_err());
    }

    #[test]
    fn import_app_writes_files_and_generates_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path();

        import_app(apps, "keihi", "経費精算", "print('hello')\n").unwrap();
        assert_eq!(
            fs::read_to_string(apps.join("keihi/app.toml")).unwrap(),
            "name = \"経費精算\"\n"
        );
        assert!(apps.join("keihi/main.py").exists());

        // 貼り付け側の app.toml が優先される
        import_app(
            apps,
            "zaiko",
            "無視される名前",
            "# === app.toml ===\nname = \"在庫\"\n# === main.py ===\nx = 1\n",
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(apps.join("zaiko/app.toml")).unwrap(),
            "name = \"在庫\"\n"
        );

        assert!(import_app(apps, "keihi", "重複", "x = 1").is_err());
        assert!(import_app(apps, "nomain", "x", "# === db.py ===\nx = 1\n").is_err());
        assert!(import_app(
            apps,
            "badtoml",
            "x",
            "# === app.toml ===\nname = [壊れてる\n# === main.py ===\nx = 1\n"
        )
        .is_err());
        assert!(!apps.join("badtoml").exists());
    }

    #[test]
    fn update_app_overwrites_only_provided_files() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path();
        import_app(apps, "todo", "ToDo", "old = 1\n").unwrap();

        update_app(apps, "todo", "# === main.py ===\nnew = 2\n").unwrap();
        assert_eq!(
            fs::read_to_string(apps.join("todo/main.py")).unwrap(),
            "new = 2\n"
        );
        // app.toml は貼り付けに含まれていないので残る
        assert_eq!(
            fs::read_to_string(apps.join("todo/app.toml")).unwrap(),
            "name = \"ToDo\"\n"
        );

        assert!(update_app(apps, "nai-app", "x = 1").is_err());
        assert!(update_app(apps, "todo", "# === app.toml ===\nname = [壊れ\n").is_err());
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
