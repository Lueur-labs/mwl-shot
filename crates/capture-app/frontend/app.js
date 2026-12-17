// Détection de la langue du navigateur (français par défaut), puis chargement des
// chaînes de l'interface. Les mêmes fichiers i18n servent au code Rust (include_str!).
(function () {
  var locale = (navigator.language || "fr").toLowerCase().startsWith("en") ? "en" : "fr";
  document.documentElement.lang = locale;
  fetch("i18n/" + locale + ".json")
    .then(function (r) {
      return r.ok ? r.json() : null;
    })
    .then(function (strings) {
      if (strings) window.i18n = strings;
    })
    .catch(function () {});
})();
