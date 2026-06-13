# PyNagaya

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

[English](README.md) | *日本語*

自分用の業務アプリ（UI付き・データ永続化あり）を複数作って手元で動かすためのデスクトップ環境。
**利用端末に Python のインストールは不要**（ポータブル Python と業務ライブラリを同梱）。

各アプリは NiceGUI 製のローカル Web サーバで、Tauri シェルが起動して個別のウィンドウに表示します。

## アーキテクチャ

- **Rust シェル** (`src-tauri/src/`): アプリのスキャン (registry.rs)・プロセス管理 (process.rs)・パス解決 (paths.rs)・IPC コマンド (lib.rs) を行うランチャー。
- **ランチャー UI** (`ui/`): 素の HTML/CSS/JS。`window.__TAURI__.core.invoke` のみ使用、npm 依存なし。
- **同梱 Python** (`src-tauri/resources/python/`): `scripts/prepare-python.ps1` が生成。git 管理外。
- **アプリ雛形** (`src-tauri/resources/template/nicegui-app/`): 新規作成時にコピーされ `{{app_name}}` が置換される。

開発契約・同梱ライブラリの一覧と使い方は [CLAUDE.md](CLAUDE.md) を参照。

## 利用端末でのインストール（Windows）

1. `PyNagaya_<バージョン>_x64-setup.exe` を実行（ユーザー単位インストール、管理者権限不要）
2. スタートメニューから **PyNagaya** を起動
3. サンプルアプリ「サンプルToDo」が入っているので、[開く] で動作確認

> 現状 Windows 専用（NSIS インストーラ・WebView2）。WebView2 は Windows 11 標準。

## 使い方

- **開く**: アプリを起動してウィンドウで表示（初回は数秒かかる）
- **停止**: アプリのプロセスを止める。アプリのウィンドウを閉じただけでは止まらない
- **ログ**: アプリの標準出力・エラーを表示（起動失敗時はここを見る）
- **＋ 新しいアプリ**: 雛形（NiceGUI の最小CRUD）から新規アプリを作成
- PyNagaya 本体を終了すると、起動中のアプリはすべて停止する

## ファイルの場所

| もの | 場所 |
|---|---|
| アプリのコード | `ドキュメント\PyNagaya\apps\<ID>\` |
| データ (SQLite) | `%APPDATA%\PyNagaya\data\<ID>\` |
| ログ | `%APPDATA%\PyNagaya\logs\<ID>.log` |

**バックアップは `%APPDATA%\PyNagaya\data` をコピーするだけ。**
アプリの再インストール・アップデートでもこれらは消えない。

## アプリの書き方

`apps/<ID>/main.py` を編集して、ランチャーで停止→開く、で反映される。
開発契約・同梱ライブラリの一覧と使い方は [CLAUDE.md](CLAUDE.md) を参照。

## 開発（ビルドマシン）

前提: Rust toolchain / Node.js / VS Build Tools / WebView2（Windows 11 標準）

```sh
powershell -ExecutionPolicy Bypass -File scripts/prepare-python.ps1   # 同梱 Python を構築（初回と依存変更時）
npm install
npm run tauri dev      # 開発実行
npm run tauri build    # NSIS インストーラ作成 → src-tauri/target/release/bundle/nsis/
cd src-tauri && cargo test   # 単体テスト
```

同梱ライブラリを追加するときは `scripts/requirements-bundle.txt` に追記して
`prepare-python.ps1` を再実行 → 再ビルド。

> 完全オフライン端末で WebView2 が無い場合のみ、`tauri.conf.json` の nsis に
> `"webviewInstallMode": { "type": "offlineInstaller" }` を追加して再ビルドする。

## コントリビュート

コントリビュート歓迎です。Issue や Pull Request の前に [CONTRIBUTING.md](CONTRIBUTING.md) を読んでください。

## セキュリティ

本アプリは `127.0.0.1` のローカル専用サーバを起動し、`apps/` に置かれた Python コードを実行します。
セキュリティモデルと脆弱性の報告方法は [SECURITY.md](SECURITY.md) を参照。

## ライセンス

[MIT](LICENSE) © Rei Kurashita

PyNagaya はポータブルな [python-build-standalone](https://github.com/astral-sh/python-build-standalone) ランタイムと、サードパーティ製 Python ライブラリ（NiceGUI, pandas など、各々が独自のライセンス）を同梱して配布します。
