import os
import sqlite3
from pathlib import Path

DB_PATH = Path(os.environ.get("APP_DATA_DIR", ".")) / "app.db"


def _conn() -> sqlite3.Connection:
    DB_PATH.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(DB_PATH)
    conn.execute("PRAGMA journal_mode=WAL")
    conn.row_factory = sqlite3.Row
    conn.execute(
        "CREATE TABLE IF NOT EXISTS items ("
        "id INTEGER PRIMARY KEY, "
        "title TEXT NOT NULL, "
        "created TEXT DEFAULT CURRENT_TIMESTAMP)"
    )
    return conn


def list_items() -> list[dict]:
    with _conn() as conn:
        return [dict(r) for r in conn.execute("SELECT * FROM items ORDER BY id DESC")]


def add_item(title: str) -> None:
    with _conn() as conn:
        conn.execute("INSERT INTO items (title) VALUES (?)", (title,))
