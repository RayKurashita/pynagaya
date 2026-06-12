# PyNagaya

自分用の業務アプリ（UI付き・データ永続化あり）を複数作って手元で動かすためのデスクトップ環境。
**利用端末に Python のインストールは不要**（ポータブル Python と業務ライブラリを同梱）。

## 利用端末でのインストール

1. `PyNagaya_0.1.0_x64-setup.exe` を実行（ユーザー単位インストール、管理者権限不要）
2. スタートメニューから **PyNagaya** を起動
3. サンプルアプリ「サンプルToDo」が入っているので、[開く] で動作確認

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

```
powershell -ExecutionPolicy Bypass -File scripts/prepare-python.ps1   # 同梱 Python を構築（初回と依存変更時）
npm install
npm run tauri dev      # 開発実行
npm run tauri build    # NSIS インストーラ作成 → src-tauri/target/release/bundle/nsis/
cd src-tauri && cargo test   # 単体テスト
```

同梱ライブラリを追加するときは `scripts/requirements-bundle.txt` に追記して
`prepare-python.ps1` を再実行 → 再ビルド。

※ 完全オフライン端末で WebView2 が無い場合のみ、`tauri.conf.json` の nsis に
`"webviewInstallMode": { "type": "offlineInstaller" }` を追加して再ビルドする。
