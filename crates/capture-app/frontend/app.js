const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;

const statusEl = document.getElementById("status");
const preview = document.getElementById("preview");
const windowsList = document.getElementById("windows");

function showImage(reply) {
  statusEl.textContent = reply.file_path;
  preview.innerHTML = "";
  const img = document.createElement("img");
  img.src = "data:image/png;base64," + reply.image_data;
  img.alt = reply.file_path;
  preview.appendChild(img);
}

document.getElementById("btn-full").addEventListener("click", async () => {
  showImage(await invoke("capture_full"));
});

document.getElementById("btn-windows").addEventListener("click", async () => {
  const windows = await invoke("list_windows");
  windowsList.innerHTML = windows
    .map((w) => `<div><button data-window-id="${w.id}">Capturer</button> ${w.app} — ${w.title} (id ${w.id})</div>`)
    .join("");
  windowsList.querySelectorAll("button[data-window-id]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      showImage(await invoke("capture_window", { windowId: Number(btn.dataset.windowId) }));
    });
  });
});

listen("capture:done", (event) => {
  statusEl.textContent = "Capture (tray) : " + event.payload;
});
