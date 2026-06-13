# Security Policy

[English](#english) | [日本語](#日本語)

## English

### Supported versions

PyNagaya is pre-1.0 and under active development. Security fixes are applied to
the latest release on the `main` branch only.

### Security model

PyNagaya is a **local-first desktop tool**, designed to run on the user's own machine:

- Each app is a NiceGUI server bound to `127.0.0.1` on a per-launch port. Nothing
  listens on an externally reachable interface by design.
- Apps are **arbitrary Python code that you place under `apps/`** and run with the
  bundled interpreter. PyNagaya does not sandbox this code — it runs with your user
  privileges. Treat an app's code the same as any script you would run yourself.
- The "paste to create / update" and AI-assisted workflows insert code that you
  paste from an external chat AI. **Review pasted code before running it**, exactly
  as you would review any code from an untrusted source.
- App data lives under `%APPDATA%\PyNagaya\data` (SQLite). The data folder contents
  (table rows) are never included in the AI prompts — only schema and row counts are.

### Reporting a vulnerability

Please **do not** open a public issue for security vulnerabilities.

Use GitHub's private vulnerability reporting:
**Security → Report a vulnerability** on the
[repository](https://github.com/RayKurashita/pynagaya/security/advisories/new).

Please include reproduction steps and the affected version. We aim to acknowledge
reports within a reasonable time and will coordinate a fix and disclosure with you.

---

## 日本語

### 対象バージョン

PyNagaya は 1.0 前の開発段階です。セキュリティ修正は `main` の最新リリースにのみ適用します。

### セキュリティモデル

PyNagaya は利用者自身の端末で動かす **ローカル前提のデスクトップツール**です。

- 各アプリは `127.0.0.1` の起動ごとのポートで listen する NiceGUI サーバです。設計上、
  外部から到達可能なインターフェースでは listen しません。
- アプリは **`apps/` 配下に置いた任意の Python コード**であり、同梱インタプリタで実行されます。
  PyNagaya はこのコードをサンドボックス化せず、あなたの権限で実行します。自分で実行するスクリプトと
  同様に扱ってください。
- 「貼り付けで作る／更新」や AI 連携ワークフローは、外部のチャット AI から貼り付けたコードを取り込みます。
  **実行前に貼り付けたコードを確認してください**（信頼できないソースのコードと同じ扱いで）。
- アプリのデータは `%APPDATA%\PyNagaya\data`（SQLite）に保存されます。AI 用プロンプトにはデータの中身
  （行データ）は含めず、スキーマと行数のみを含めます。

### 脆弱性の報告

セキュリティ脆弱性については、**公開 Issue を立てないでください。**

GitHub の非公開報告機能をご利用ください:
[リポジトリ](https://github.com/RayKurashita/pynagaya/security/advisories/new) の
**Security → Report a vulnerability**。

再現手順と影響を受けるバージョンを添えてください。妥当な期間内に確認し、修正と公開について連携します。
