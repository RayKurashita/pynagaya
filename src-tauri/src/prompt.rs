use crate::{paths, process, registry};
use std::path::Path;
use tauri::AppHandle;

const CONTROL: &str = r#"あなたは PyNagaya（個人用業務アプリ基盤）で動く Python アプリを書きます。以下の制約を厳守してください。

# 実行環境
{env_info}
- Windows 上のポータブル同梱ランタイムで実行される。pip は使えない
- 上記の同梱ライブラリと Python 標準ライブラリ（sqlite3, csv, json, zipfile, pathlib など）以外の import は禁止

# アプリの契約
- エントリは main.py。PyNagaya が環境変数 APP_PORT / APP_DATA_DIR / APP_ID を渡して起動する
- 127.0.0.1 の APP_PORT で HTTP を listen する（UI は NiceGUI を使う）
- データ永続化は APP_DATA_DIR 配下の SQLite。接続は操作毎に開閉し、PRAGMA journal_mode=WAL、操作毎に commit する
- プロセスは予告なく強制終了される前提で書く（graceful shutdown は来ない）
- main.py は必ず次の形で終える:
  if __name__ in {"__main__", "__mp_main__"}:
      ui.run(host="127.0.0.1", port=int(os.environ.get("APP_PORT", "8101")), title="<アプリ名>", show=False, reload=False)

# ライブラリ固有の注意（バージョン固有・必ず守る）
- ui.aggrid（AG Grid）は同梱が v34 系で「新 Theming API」。テーマは引数 theme= に "quartz" / "balham" / "material" / "alpine" の4語のみ（既定 quartz）。`.classes("ag-theme-balham")` などレガシーのテーマCSSクラスは描画が壊れるので使用禁止
  例: ui.aggrid({"columnDefs": [{"headerName": "名前", "field": "name"}], "rowData": [...]}, theme="balham")
  グリッドが見えない時は .style("height: 400px") で高さを与える。列定義・グリッドAPIは AG Grid v34 準拠で書く

# 出力形式（厳守）
すべてのファイルを 1 つのコードブロックにまとめ、ファイルごとに次の区切り行を置く:
# === app.toml ===
name = "<表示名>"
# === main.py ===
（コード）
# === db.py ===
（コード）
app.toml は name の 1 行だけでよい。説明はコードブロックの外に短く書く。
"#;

const REFACTOR_SUFFIX: &str = r#"
# 既存アプリ（改修対象）
以下が現在のソースコードと、実機の DB の状態です。
- 既存データを壊さないこと
- スキーマ変更が必要な場合は、冪等なマイグレーション（CREATE TABLE IF NOT EXISTS / ALTER TABLE を例外処理で包む等）を db.py の初期化に組み込むこと
- 改修後も上記の出力形式で全ファイルを出力すること

## 現在のソースコード
{sources}

## 現在の DB スキーマ（実機の sqlite_master より）
{schema}
"#;

const VERSIONS_PY: &str = r#"
import sys, importlib.metadata as m
print(f"- Python {sys.version.split()[0]}")
print("- 同梱ライブラリ（これ以外の外部ライブラリは使用禁止）:")
for n in ["nicegui","pandas","openpyxl","xlsxwriter","requests","pypdf","reportlab","python-docx","pillow","python-dateutil","jpholiday","chardet"]:
    try:
        print(f"  - {n} {m.version(n)}")
    except m.PackageNotFoundError:
        pass
"#;

const SCHEMA_PY: &str = r#"
import sys, sqlite3, pathlib
d = pathlib.Path(sys.argv[1])
dbs = sorted(d.glob("*.db")) if d.is_dir() else []
if not dbs:
    print("(DB ファイルはまだありません。初回起動時に db.py が作成します)")
for db in dbs:
    print(f"-- {db.name}")
    conn = sqlite3.connect(db)
    rows = conn.execute(
        "select name, sql from sqlite_master where type='table' and name not like 'sqlite_%'"
    ).fetchall()
    if not rows:
        print("(テーブルなし)")
    for name, sql in rows:
        count = conn.execute(f'select count(*) from "{name}"').fetchone()[0]
        print(f"{sql};  -- 現在 {count} 行")
"#;

fn env_info(app: &AppHandle) -> String {
    let python = paths::python_exe(app);
    process::run_python(&python, VERSIONS_PY, &[]).unwrap_or_else(|_| {
        "- Python 3.12\n- 同梱ライブラリ（これ以外の外部ライブラリは使用禁止）: nicegui, pandas, openpyxl, xlsxwriter, requests, pypdf, reportlab, python-docx, pillow, python-dateutil, jpholiday, chardet".to_string()
    })
}

pub fn new_app_prompt(app: &AppHandle) -> String {
    CONTROL.replace("{env_info}", env_info(app).trim_end())
}

fn collect_sources(app_dir: &Path) -> String {
    let mut out = String::new();
    let Ok(read_dir) = std::fs::read_dir(app_dir) else {
        return "(ソースを読めませんでした)".to_string();
    };
    let mut entries: Vec<_> = read_dir.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                out.push_str(&format!("# === {name} ===\n{}\n", text.trim_end()));
            }
            Err(_) => continue,
        }
    }
    out
}

pub fn app_prompt(app: &AppHandle, id: &str) -> Result<String, String> {
    let entry = registry::scan(&paths::apps_dir())
        .into_iter()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("アプリ \"{id}\" が見つかりません"))?;
    let sources = collect_sources(&entry.dir);
    let data_dir = paths::data_dir(id);
    let schema = process::run_python(
        &paths::python_exe(app),
        SCHEMA_PY,
        &[&data_dir.to_string_lossy()],
    )
    .unwrap_or_else(|e| format!("(スキーマ取得に失敗: {e})"));
    Ok(new_app_prompt(app)
        + &REFACTOR_SUFFIX
            .replace("{sources}", sources.trim_end())
            .replace("{schema}", schema.trim_end()))
}
