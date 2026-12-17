const { invoke } = window.__TAURI__.core;

function readForm() {
  return {
    output_dir: document.getElementById("output-dir").value.trim(),
    format: document.getElementById("format").value,
    shortcut: document.getElementById("shortcut").value.trim(),
  };
}

function fillForm(settings) {
  document.getElementById("output-dir").value = settings.output_dir;
  document.getElementById("format").value = settings.format;
  document.getElementById("shortcut").value = settings.shortcut;
}

async function loadSettings() {
  try {
    fillForm(await invoke("get_settings"));
  } catch (error) {
    document.getElementById("status").textContent = "Lecture impossible : " + error;
  }
}

document
  .getElementById("settings-form")
  .addEventListener("submit", async (event) => {
    event.preventDefault();
    const status = document.getElementById("status");
    try {
      await invoke("save_settings", { settings: readForm() });
      status.textContent = "Réglages enregistrés.";
    } catch (error) {
      status.textContent = "Échec de l'enregistrement : " + error;
    }
  });

loadSettings();
