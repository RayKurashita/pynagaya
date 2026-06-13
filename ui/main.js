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
  // 長いメッセージは読み切れるまで表示を延ばす（クリックで即閉じ）
  const duration = isError ? Math.min(12000, 4000 + msg.length * 40) : 2500;
  toastTimer = setTimeout(() => { el.className = ""; }, duration);
  el.onclick = () => { clearTimeout(toastTimer); el.className = ""; };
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

const STATUS_ORDER = { running: 0, starting: 1, error: 2, stopped: 3 };

function visibleApps() {
  const q = document.getElementById("search").value.trim().toLowerCase();
  const sort = document.getElementById("sort").value;
  let list = apps;
  if (q) {
    list = list.filter((a) => a.name.toLowerCase().includes(q) || a.id.includes(q));
  }
  list = [...list];
  if (sort === "name") {
    list.sort((a, b) => a.name.localeCompare(b.name, "ja"));
  } else if (sort === "status") {
    list.sort((a, b) =>
      (STATUS_ORDER[a.status] ?? 9) - (STATUS_ORDER[b.status] ?? 9) ||
      a.name.localeCompare(b.name, "ja"));
  }
  // "id" はバックエンドの並び（ID昇順）のまま
  return list;
}

function render() {
  if (apps.length === 0) {
    listEl.innerHTML = '<p class="empty">アプリがありません。「＋ 新しいアプリ」から作成してください。</p>';
    return;
  }
  const list = visibleApps();
  if (list.length === 0) {
    listEl.innerHTML = '<p class="empty">検索に一致するアプリがありません。</p>';
    return;
  }
  listEl.innerHTML = "";
  for (const a of list) {
    const isBusy = busy.has(a.id);
    // open_app 実行中はポーリング反映を待たず即「起動中」表示にする
    const status = isBusy && a.status === "stopped" ? "starting" : a.status;
    const active = status === "running" || status === "starting";
    const meta = [esc(a.id)];
    if (a.port) meta.push(":" + a.port + (a.fixed_port ? " 📌" : ""));
    else if (a.fixed_port) meta.push("固定 :" + a.fixed_port);
    meta.push(STATUS_LABEL[status] ?? status);
    if (a.mem_mb != null) meta.push(a.mem_mb + "MB");
    if (a.cpu != null && a.cpu >= 1) meta.push(Math.round(a.cpu) + "%");
    const card = document.createElement("div");
    card.className = "card";
    card.innerHTML = `
      <div class="card-head">
        <span class="dot ${status}"></span>
        <span class="name">${esc(a.name)}</span>
        <span class="meta">${meta.join(" · ")}</span>
      </div>
      ${a.error ? `<pre class="card-error">${esc(a.error)}</pre>` : ""}
      <div class="card-actions">
        <button data-act="open" ${isBusy ? "disabled" : ""}>${isBusy ? "起動中..." : "開く"}</button>
        <button data-act="stop" ${active ? "" : "disabled"}>停止</button>
        <button data-act="log" class="ghost">ログ</button>
        <button data-act="prompt" class="ghost">🤖 AI用コピー</button>
        <button data-act="update" class="ghost">📥 貼り付けで更新</button>
        <button data-act="settings" class="ghost">⚙️ 設定</button>
        <button data-act="dup" class="ghost">⧉ 複製</button>
        <button data-act="backup" class="ghost">💾 バックアップ</button>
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
    card.querySelector('[data-act="settings"]').onclick = () => openSettingsDialog(a);
    card.querySelector('[data-act="dup"]').onclick = () => openDupDialog(a);
    card.querySelector('[data-act="backup"]').onclick = () => backupApp(a);
    card.querySelector('[data-act="code"]').onclick = () => invoke("open_folder", { target: "code", id: a.id });
    card.querySelector('[data-act="data"]').onclick = () => invoke("open_folder", { target: "data", id: a.id });
    card.querySelector('[data-act="delete"]').onclick = () => openConfirmDelete(a);
    listEl.appendChild(card);
  }
}

async function openApp(id) {
  if (busy.has(id)) return;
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

async function backupApp(a) {
  if (a.status === "running" || a.status === "starting") {
    toast("実行中です。完全なバックアップには先に停止してください（このまま続行も可能ですが書き込み中だと不整合の恐れ）", true);
  }
  try {
    const path = await invoke("export_app", { id: a.id });
    toast(`バックアップを作成しました: ${path}`);
  } catch (e) {
    toast(String(e), true);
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
  let firstLoad = true;
  const update = async () => {
    const body = document.getElementById("log-body");
    // ユーザーが過去ログを遡って読んでいる間は自動スクロールしない
    const atBottom = body.scrollHeight - body.scrollTop - body.clientHeight < 16;
    try {
      const text = await invoke("read_log", { id: logAppId, maxLines: 300 });
      if (body.textContent !== text) {
        body.textContent = text || "(ログはまだありません)";
        if (firstLoad || atBottom) body.scrollTop = body.scrollHeight;
      }
      firstLoad = false;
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

const settingsDialog = document.getElementById("settings-dialog");
let settingsTargetId = null;

function openSettingsDialog(a) {
  settingsTargetId = a.id;
  document.getElementById("settings-title").textContent = `設定 — ${a.name}（${a.id}）`;
  document.getElementById("settings-name").value = a.name;
  document.getElementById("settings-port").value = a.fixed_port ?? "";
  document.getElementById("settings-error").textContent = "";
  settingsDialog.showModal();
}

document.getElementById("settings-cancel").onclick = () => settingsDialog.close();
document.getElementById("settings-ok").onclick = async () => {
  const name = document.getElementById("settings-name").value.trim();
  const portRaw = document.getElementById("settings-port").value.trim();
  let port = null;
  if (portRaw !== "") {
    port = Number(portRaw);
    if (!Number.isInteger(port) || port < 1024 || port > 65535) {
      document.getElementById("settings-error").textContent = "ポートは 1024〜65535 で指定してください（空欄なら自動割当）";
      return;
    }
  }
  try {
    await invoke("set_app_settings", { id: settingsTargetId, name, port });
    settingsDialog.close();
    toast(`「${name}」の設定を保存しました`);
    refresh();
  } catch (e) {
    document.getElementById("settings-error").textContent = String(e);
  }
};

const dupDialog = document.getElementById("dup-dialog");
let dupTargetId = null;

function openDupDialog(a) {
  dupTargetId = a.id;
  document.getElementById("dup-title").textContent = `アプリを複製 — ${a.name}（${a.id}）`;
  document.getElementById("dup-name").value = `${a.name}のコピー`;
  document.getElementById("dup-id").value = "";
  document.getElementById("dup-error").textContent = "";
  dupDialog.showModal();
}

document.getElementById("dup-cancel").onclick = () => dupDialog.close();
document.getElementById("dup-ok").onclick = async () => {
  const newName = document.getElementById("dup-name").value.trim();
  const newId = document.getElementById("dup-id").value.trim();
  try {
    await invoke("duplicate_app", { id: dupTargetId, newId, newName });
    dupDialog.close();
    toast(`「${newId}」として複製しました`);
    refresh();
  } catch (e) {
    document.getElementById("dup-error").textContent = String(e);
  }
};

document.getElementById("search").oninput = () => render();
document.getElementById("sort").onchange = () => render();

const autostartToggle = document.getElementById("autostart-toggle");
(async () => {
  try {
    autostartToggle.checked = await invoke("get_autostart");
  } catch (e) {
    console.error(e);
  }
})();
autostartToggle.onchange = async () => {
  try {
    await invoke("set_autostart", { enabled: autostartToggle.checked });
    toast(autostartToggle.checked ? "Windows起動時に自動で開きます" : "自動起動をオフにしました");
  } catch (e) {
    autostartToggle.checked = !autostartToggle.checked;
    toast(String(e), true);
  }
};

refresh();
setInterval(refresh, 2000);
