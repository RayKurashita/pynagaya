# PyNagaya — アプリ開発ガイド

Tauri v2 シェル + 同梱ポータブル Python (3.12) で、個人用業務アプリを複数ホストするデスクトップ環境。
各アプリは NiceGUI 製のローカル Web サーバで、個別の WebviewWindow に表示される。

## アーキテクチャ

- Rust (`src-tauri/src/`): ランチャー。アプリのスキャン (registry.rs)・プロセス管理 (process.rs)・パス解決 (paths.rs)・IPC コマンド (lib.rs)
- ランチャー UI (`ui/`): 素の HTML/CSS/JS。`window.__TAURI__.core.invoke` のみ使用、npm 依存なし
- 同梱 Python (`src-tauri/resources/python/`): `scripts/prepare-python.ps1` が生成。git 管理外
- アプリ雛形 (`src-tauri/resources/template/nicegui-app/`): create_app がコピーして `{{app_name}}` を置換

## アプリ開発契約（これを守れば何でも動く）

- 場所: `ドキュメント\PyNagaya\apps\<id>\`（id は英小文字・数字・ハイフン 2〜31 文字）
- `app.toml` 必須: `name = "表示名"`（任意: `entry = "main.py"`、`port = 8101` で固定ポート）
- シェルが渡す環境変数: `APP_PORT`（既定は毎回動的割当。app.toml に `port` があればその固定値）, `APP_DATA_DIR`（作成済み）, `APP_ID`, `PYTHONUTF8=1`
- アプリは `127.0.0.1:$APP_PORT` で HTTP を listen する（30秒以内に listen 開始しないとタイムアウト）
- 永続化は `$APP_DATA_DIR` 配下に置く（SQLite 推奨。雛形の db.py が WAL + 都度 commit で実装済み）
- 停止は taskkill によるツリーキル（graceful shutdown は来ない）。SQLite は操作毎 commit にすること

NiceGUI の決まり文句:

```python
if __name__ in {"__main__", "__mp_main__"}:
    ui.run(host="127.0.0.1", port=int(os.environ.get("APP_PORT", "8101")),
           title="アプリ名", show=False, reload=False)
```

## 同梱ライブラリ（利用端末で pip 不可。これだけで解決すること）

| ライブラリ | 典型用途 |
|---|---|
| nicegui | アプリ UI（テーブル・フォーム・ダイアログ・通知・ui.echart でグラフ） |
| pandas | 表データの集計・変換 |
| openpyxl / xlsxwriter | Excel 読み書き / 高速書き出し・書式 |
| requests | HTTP・社内 API 呼び出し |
| pypdf | PDF 結合・分割・テキスト抽出 |
| reportlab | PDF 帳票生成。日本語は `UnicodeCIDFont("HeiseiKakuGo-W5")` |
| python-docx | Word 文書生成 |
| pillow | 画像処理 |
| python-dateutil / jpholiday | 日付計算 / 日本の祝日・営業日判定 |
| chardet | 文字コード判定（CP932/UTF-8 混在 CSV 対策） |

標準ライブラリも当然使える: sqlite3, csv, json, zipfile, smtplib, pathlib など。
実際のバージョンは `scripts/requirements-bundle.lock.txt`。

**ライブラリを追加したいとき**: `scripts/requirements-bundle.txt` に追記 →
`powershell -ExecutionPolicy Bypass -File scripts/prepare-python.ps1` → `npm run tauri build` で再配布。

## 新しいアプリの作り方

1. ランチャーの「＋ 新しいアプリ」（または `apps/` にフォルダ＋ app.toml + main.py を手で作成）
2. `main.py` を編集 → ランチャーで [停止] → [開く] で反映
3. 起動に失敗したら [ログ] を確認（stderr がそのまま出る）

## AI（チャット）との連携ワークフロー

Claude Code がない端末でも、コピペ2回でアプリを作成・改修できる:

- **新規**: ヘッダーの「🤖 AI用プロンプト」→ 制約プロンプト（契約・同梱ライブラリ実バージョン・使用禁止の明示・出力形式）がクリップボードに入る → チャット AI に貼って要件を書く → 出力を「📋 貼り付けで作る」に貼る
- **改修**: アプリカードの「🤖 AI用コピー」→ 制約プロンプト＋全ソース＋**実機 DB のスキーマと行数**が入る → AI に改修依頼 → 出力を同カードの「📥 貼り付けで更新」に貼る（自動で停止→含まれるファイルだけ上書き。DB は残る）

貼り付けインポートの形式（プロンプトが AI に強制する）:

```
# === app.toml ===
name = "表示名"
# === main.py ===
（コード）
# === db.py ===
（コード）
```

区切り行がなければ全体を main.py として扱う。``` フェンスと最初の区切り前の説明文は自動除去。
DB の中身（行データ）はプロンプトに含めない仕様（業務データ保護）。スキーマと行数のみ。

## 開発コマンド（ビルドマシン）

```
npm run tauri dev                 # 開発実行（resources は src-tauri/ 直下を直接参照）
cd src-tauri && cargo test        # Rust 単体テスト
npm run tauri build               # NSIS インストーラ → src-tauri/target/release/bundle/nsis/
```

## 罠・既決事項

- `time` クレートは 0.3.47 に固定（0.3.48 が coherence 破壊。Cargo.lock 維持）
- このマシンは Norton の TLS スキャンあり: npm は `cafile`、cargo は `~/.cargo/config.toml`、pip は prepare-python.ps1 内 `PIP_CERT` で対応済み。curl 直叩きは `--ssl-no-revoke` が必要
- PowerShell から tar を使うときは `$env:WINDIR\System32\tar.exe`（Git Bash の GNU tar が PATH を先取りする）
- `PYNAGAYA_ROOT` 環境変数で apps/data/logs のルートを差し替え可能（テスト用）
- アプリ窓を閉じてもプロセスは生存。停止はランチャーから（仕様）
