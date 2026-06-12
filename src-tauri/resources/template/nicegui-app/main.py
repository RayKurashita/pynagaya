import os

from nicegui import ui

import db


@ui.page("/")
def index() -> None:
    columns = [
        {"name": "title", "label": "件名", "field": "title", "align": "left"},
        {"name": "created", "label": "登録日時", "field": "created"},
    ]
    with ui.column().classes("w-full max-w-3xl mx-auto p-4"):
        ui.label("{{app_name}}").classes("text-2xl font-bold")
        table = ui.table(columns=columns, rows=db.list_items(), row_key="id").classes("w-full")

        def add() -> None:
            if not title.value:
                ui.notify("件名を入力してください", type="warning")
                return
            db.add_item(title.value)
            table.rows = db.list_items()
            title.value = ""
            dlg.close()
            ui.notify("追加しました", type="positive")

        with ui.dialog() as dlg, ui.card():
            title = ui.input("件名").classes("w-64")
            with ui.row():
                ui.button("キャンセル", on_click=dlg.close).props("flat")
                ui.button("保存", on_click=add)

        ui.button("＋ 追加", on_click=dlg.open)


if __name__ in {"__main__", "__mp_main__"}:
    ui.run(
        host="127.0.0.1",
        port=int(os.environ.get("APP_PORT", "8101")),
        title="{{app_name}}",
        show=False,
        reload=False,
    )
