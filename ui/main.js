const { invoke } = window.__TAURI__.core;

const listEl = document.getElementById("app-list");
const newDialog = document.getElementById("new-dialog");
const importDialog = document.getElementById("import-dialog");
const logDialog = document.getElementById("log-dialog");

let toastTimer = null;
function toast(msg, isError = false) {
  const el = document.getElementById("toast");
  el.textContent = msg;
  el.className = isError ? "show error" : "show";
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { el.className = ""; }, isError ? 4000 : 2000);
}

let apps = [];
const busy = new Set();
let logAppId = null;
let logTimer = null;

const STATUS_LABEL = {
  running: "実行中",
  starting: "起動中",
  stopped: "停止",
  error: "エラー",
};

function esc(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  }[c]));
}

async function refresh() {
  try {
    apps = await invoke("list_apps");
    render();
  } catch (e) {
    console.error(e);
  }
}

function render() {
  if (apps.length === 0) {
    listEl.innerHTML = '<p class="empty">アプリがありません。「＋ 新しいアプリ」から作成してください。</p>';
    return;
  }
  listEl.innerHTML = "";
  for (const a of apps) {
    const isBusy = busy.has(a.id);
    const active = a.status === "running" || a.status === "starting";
    const card = document.createElement("div");
    card.className = "card";
    card.innerHTML = `
      <div class="card-head">
        <span class="dot ${a.status}"></span>
        <span class="name">${esc(a.name)}</span>
        <span class="meta">${esc(a.id)}${a.port ? " · :" + a.port : ""} · ${STATUS_LABEL[a.status] ?? a.status}</span>
      </div>
      ${a.error ? `<pre class="card-error">${esc(a.error)}</pre>` : ""}
      <div class="card-actions">
        <button data-act="open" ${isBusy ? "disabled" : ""}>${isBusy ? "起動中..." : "開く"}</button>
        <button data-act="stop" ${active ? "" : "disabled"}>停止</button>
        <button data-act="log" class="ghost">ログ</button>
        <button data-act="prompt" class="ghost">🤖 AI用コピー</button>
        <button data-act="update" class="ghost">📥 貼り付けで更新</button>
        <button data-act="code" class="ghost">コードフォルダ</button>
        <button data-act="data" class="ghost">データフォルダ</button>
        <button data-act="delete" class="ghost danger">🗑 削除</button>
      </div>`;
    card.querySelector('[data-act="open"]').onclick = () => openApp(a.id);
    card.querySelector('[data-act="stop"]').onclick = () => stopApp(a.id);
    card.querySelector('[data-act="log"]').onclick = () => showLog(a.id, a.name);
    card.querySelector('[data-act="prompt"]').onclick = async () => {
      try {
        await invoke("copy_app_prompt", { id: a.id });
        toast("改修用プロンプト（ソース+DBスキーマ入り）をコピーしました");
      } catch (e) {
        toast(String(e), true);
      }
    };
    card.querySelector('[data-act="update"]').onclick = () => openImportDialog(a);
    card.querySelector('[data-act="code"]').onclick = () => invoke("open_folder", { target: "code", id: a.id });
    card.querySelector('[data-act="data"]').onclick = () => invoke("open_folder", { target: "data", id: a.id });
    card.querySelector('[data-act="delete"]').onclick = () => openConfirmDelete(a);
    listEl.appendChild(card);
  }
}

async function openApp(id) {
  busy.add(id);
  render();
  try {
    await invoke("open_app", { id });
  } catch (e) {
    console.error(e);
  } finally {
    busy.delete(id);
    refresh();
  }
}

async function stopApp(id) {
  try {
    await invoke("stop_app", { id });
  } finally {
    refresh();
  }
}

async function showLog(id, name) {
  logAppId = id;
  document.getElementById("log-title").textContent = `ログ — ${name}`;
  const update = async () => {
    const body = document.getElementById("log-body");
    try {
      const text = await invoke("read_log", { id: logAppId, maxLines: 300 });
      body.textContent = text || "(ログはまだありません)";
      body.scrollTop = body.scrollHeight;
    } catch (e) {
      body.textContent = String(e);
    }
  };
  await update();
  logDialog.showModal();
  logTimer = setInterval(update, 1000);
}

logDialog.addEventListener("close", () => {
  clearInterval(logTimer);
  logTimer = null;
  logAppId = null;
});
document.getElementById("log-close").onclick = () => logDialog.close();
document.getElementById("log-copy").onclick = async () => {
  try {
    await invoke("copy_text", { text: document.getElementById("log-body").textContent });
    toast("ログをコピーしました");
  } catch (e) {
    toast(String(e), true);
  }
};

const confirmDialog = document.getElementById("confirm-dialog");
let deleteTargetId = null;

function openConfirmDelete(a) {
  deleteTargetId = a.id;
  document.getElementById("confirm-message").textContent =
    `「${a.name}」（${a.id}）のコードフォルダを削除します。実行中なら停止されます。元に戻せません。`;
  document.getElementById("confirm-delete-data").checked = false;
  confirmDialog.showModal();
}

document.getElementById("confirm-cancel").onclick = () => confirmDialog.close();
document.getElementById("confirm-ok").onclick = async () => {
  const deleteData = document.getElementById("confirm-delete-data").checked;
  try {
    await invoke("delete_app", { id: deleteTargetId, deleteData });
    confirmDialog.close();
    toast(`「${deleteTargetId}」を削除しました`);
    refresh();
  } catch (e) {
    confirmDialog.close();
    toast(String(e), true);
  }
};

document.getElementById("new-app-btn").onclick = () => {
  document.getElementById("new-name").value = "";
  document.getElementById("new-id").value = "";
  document.getElementById("new-error").textContent = "";
  newDialog.showModal();
};
document.getElementById("new-cancel").onclick = () => newDialog.close();
document.getElementById("new-create").onclick = async () => {
  const name = document.getElementById("new-name").value.trim();
  const id = document.getElementById("new-id").value.trim();
  try {
    await invoke("create_app", { id, name });
    newDialog.close();
    refresh();
  } catch (e) {
    document.getElementById("new-error").textContent = String(e);
  }
};

document.getElementById("new-prompt-btn").onclick = async () => {
  try {
    await invoke("copy_new_app_prompt");
    toast("新規アプリ用プロンプトをコピーしました。AIに貼って依頼してください");
  } catch (e) {
    toast(String(e), true);
  }
};

let updateTargetId = null; // null = 新規作成モード、ID あり = 更新モード

function openImportDialog(targetApp = null) {
  updateTargetId = targetApp ? targetApp.id : null;
  document.getElementById("import-title").textContent = targetApp
    ? `貼り付けで更新 — ${targetApp.name}（${targetApp.id}）`
    : "貼り付けでアプリを作る";
  document.getElementById("import-name-label").style.display = targetApp ? "none" : "";
  document.getElementById("import-id-label").style.display = targetApp ? "none" : "";
  document.getElementById("import-create").textContent = targetApp ? "更新（停止して上書き）" : "作成";
  document.getElementById("import-name").value = "";
  document.getElementById("import-id").value = "";
  document.getElementById("import-content").value = "";
  document.getElementById("import-error").textContent = "";
  importDialog.showModal();
}

document.getElementById("import-app-btn").onclick = () => openImportDialog();
document.getElementById("import-cancel").onclick = () => importDialog.close();
document.getElementById("import-create").onclick = async () => {
  const content = document.getElementById("import-content").value;
  try {
    if (updateTargetId) {
      await invoke("update_app", { id: updateTargetId, content });
      importDialog.close();
      toast(`「${updateTargetId}」を更新しました。[開く] で新しいコードが起動します`);
    } else {
      const name = document.getElementById("import-name").value.trim();
      const id = document.getElementById("import-id").value.trim();
      await invoke("import_app", { id, name, content });
      importDialog.close();
      toast(`アプリ「${id}」を作成しました`);
    }
    refresh();
  } catch (e) {
    document.getElementById("import-error").textContent = String(e);
  }
};

document.getElementById("open-apps-folder").onclick = () => invoke("open_folder", { target: "code", id: null });
document.getElementById("open-data-folder").onclick = () => invoke("open_folder", { target: "data", id: null });

refresh();
setInterval(refresh, 2000);
