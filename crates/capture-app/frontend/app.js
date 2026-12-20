const { invoke } = window.__TAURI__.core;
const { open } = window.__TAURI__.dialog;

const form = document.getElementById("settings-form");
const outputDirInput = document.getElementById("output-dir");
const outputDirHint = document.getElementById("output-dir-hint");
const formatSelect = document.getElementById("format");
const qualityRow = document.getElementById("quality-row");
const qualityInput = document.getElementById("quality");
const qualityValue = document.getElementById("quality-value");
const defaultModeSelect = document.getElementById("default-mode");
const shortcutInput = document.getElementById("shortcut");
const browseButton = document.getElementById("browse");
const statusEl = document.getElementById("status");

function setStatus(message, kind) {
  statusEl.textContent = message;
  statusEl.className = kind || "";
}

/// Affiche ou masque la ligne qualité JPEG selon le format sélectionné.
function updateQualityVisibility() {
  const isJpeg = formatSelect.value === "jpeg";
  qualityRow.hidden = !isJpeg;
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
    qualityInput.value = settings.quality || 80;
    qualityValue.textContent = qualityInput.value;
    defaultModeSelect.value = settings.default_mode || "screen";
    shortcutInput.value = settings.shortcut;
    updateQualityVisibility();
  } catch (err) {
    setStatus("Lecture des réglages impossible : " + err, "err");
  }
}

// Met à jour la visibilité qualité quand le format change.
formatSelect.addEventListener("change", updateQualityVisibility);

// Met à jour l'affichage de la valeur qualité quand le slider bouge.
qualityInput.addEventListener("input", () => {
  qualityValue.textContent = qualityInput.value;
});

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
        quality: parseInt(qualityInput.value, 10),
        default_mode: defaultModeSelect.value,
        shortcut: shortcutInput.value.trim(),
      },
    });
    setStatus("Réglages enregistrés.", "ok");
  } catch (err) {
    setStatus("Échec de l'enregistrement : " + err, "err");
  }
});

init();
