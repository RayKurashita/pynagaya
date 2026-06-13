# Contributing to PyNagaya

Thanks for your interest in contributing! This guide is written in Japanese below;
the short version: open an issue to discuss non-trivial changes first, keep
`cargo fmt` / `cargo clippy` / `cargo test` green, and use Conventional Commit
messages. The full app development contract lives in [CLAUDE.md](CLAUDE.md).

---

PyNagaya へのコントリビュートを歓迎します。以下のガイドラインに沿ってご協力ください。

## はじめに

- 小さな修正（typo・ドキュメント・軽微なバグ）は、そのまま Pull Request を送ってもらって構いません。
- 機能追加・挙動変更・リファクタなど影響が大きいものは、先に [Issue](https://github.com/RayKurashita/pynagaya/issues) を立てて方針を相談してください。

## 開発環境のセットアップ

前提とビルド手順は [README.ja.md の「開発（ビルドマシン）」](README.ja.md#開発ビルドマシン) を参照してください。

```sh
powershell -ExecutionPolicy Bypass -File scripts/prepare-python.ps1   # 同梱 Python を構築
npm install
npm run tauri dev      # 開発実行
```

> 現状はビルド・配布とも **Windows 専用**（NSIS インストーラ・WebView2・PowerShell スクリプト前提）です。

## コードの作法

### Rust (`src-tauri/`)

PR を送る前に、以下がすべて通ることを確認してください。

```sh
cd src-tauri
cargo fmt
cargo clippy -- -D warnings
cargo test
```

- `unwrap()` / `expect()` はテストと「起き得ない」状態に限定し、本番コードでは `Result` と `?` で伝播する。
- エラーを握りつぶさない（silent catch しない）。ユーザーに見せるメッセージは平易に、詳細はログへ。

### ランチャー UI (`ui/`)

- 素の HTML/CSS/JS のまま維持してください。**npm ランタイム依存を追加しない**方針です。
- Tauri との通信は `window.__TAURI__.core.invoke` のみを使います。

### Python アプリ／雛形

- 同梱アプリ・雛形は「アプリ開発契約」に従います。契約の全文と同梱ライブラリ一覧は [CLAUDE.md](CLAUDE.md) を参照。
- 同梱ライブラリを増やす変更は影響が大きい（配布サイズ・再ビルド）ため、必ず Issue で相談してください。

## コミットメッセージ

[Conventional Commits](https://www.conventionalcommits.org/) 形式を使います。

```
<type>: <概要>

<本文（任意）>
```

`type` は `feat` / `fix` / `refactor` / `docs` / `test` / `chore` / `perf` / `ci` のいずれか。

## Pull Request

1. `main` から作業ブランチを切る。
2. 変更内容と動機を PR 本文に書く（関連 Issue があればリンク）。
3. Rust 変更なら `cargo fmt` / `cargo clippy` / `cargo test` が green であること。
4. 挙動が変わる変更は、手元での確認手順を PR に記載してください（Windows 環境での動作確認が前提です）。

## ライセンス

コントリビュートされたコードは、本リポジトリの [MIT License](LICENSE) の下で公開されることに同意したものとみなします。
