const { invoke } = window.__TAURI__.core;
const { open } = window.__TAURI__.dialog;

const form = document.getElementById("settings-form");
const outputDirInput = document.getElementById("output-dir");
const outputDirHint = document.getElementById("output-dir-hint");
const formatSelect = document.getElementById("format");
const shortcutInput = document.getElementById("shortcut");
const browseButton = document.getElementById("browse");
const statusEl = document.getElementById("status");

function setStatus(message, kind) {
  statusEl.textContent = message;
  statusEl.className = kind || "";
}

async function init() {
  try {
    const [settings, defaultDir] = await Promise.all([
      invoke("load_settings"),
      invoke("default_output_dir"),
    ]);
    outputDirInput.value = settings.output_dir;
    outputDirInput.placeholder = defaultDir;
    outputDirHint.textContent = defaultDir
      ? "Dossier par défaut : " + defaultDir
      : "";
    formatSelect.value = settings.format || "png";
    shortcutInput.value = settings.shortcut;
  } catch (err) {
    setStatus("Lecture des réglages impossible : " + err, "err");
  }
}

browseButton.addEventListener("click", async () => {
  try {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected === "string" && selected.length > 0) {
      outputDirInput.value = selected;
    }
  } catch (err) {
    setStatus("Sélection du dossier impossible : " + err, "err");
  }
});

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  setStatus("Enregistrement…");
  try {
    await invoke("save_settings", {
      settings: {
        output_dir: outputDirInput.value.trim(),
        format: formatSelect.value,
        shortcut: shortcutInput.value.trim(),
      },
    });
    setStatus("Réglages enregistrés.", "ok");
  } catch (err) {
    setStatus("Échec de l'enregistrement : " + err, "err");
  }
});

init();
