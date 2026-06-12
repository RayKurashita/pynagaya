const { invoke } = window.__TAURI__.core;

const listEl = document.getElementById("app-list");
const newDialog = document.getElementById("new-dialog");
const logDialog = document.getElementById("log-dialog");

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
        <button data-act="code" class="ghost">コードフォルダ</button>
        <button data-act="data" class="ghost">データフォルダ</button>
      </div>`;
    card.querySelector('[data-act="open"]').onclick = () => openApp(a.id);
    card.querySelector('[data-act="stop"]').onclick = () => stopApp(a.id);
    card.querySelector('[data-act="log"]').onclick = () => showLog(a.id, a.name);
    card.querySelector('[data-act="code"]').onclick = () => invoke("open_folder", { target: "code", id: a.id });
    card.querySelector('[data-act="data"]').onclick = () => invoke("open_folder", { target: "data", id: a.id });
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

document.getElementById("open-apps-folder").onclick = () => invoke("open_folder", { target: "code", id: null });
document.getElementById("open-data-folder").onclick = () => invoke("open_folder", { target: "data", id: null });

refresh();
setInterval(refresh, 2000);
