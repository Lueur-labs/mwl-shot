use base64::Engine;
use capture_core::{
    CaptureOptions, CaptureProvider, CaptureResult, MaskMode, MaskZone, OutputFormat, Rect,
    TerminalOptions, CAPTURE_MIME_TYPE,
};
use serde_json::{json, Value};
use std::fs;

/// Schéma JSON commun du paramètre `masks` des outils de capture image.
fn masks_schema() -> Value {
    json!({
        "type": "array",
        "description": "Zones à masquer de façon irréversible, en pixels dans l'image capturée (origine en haut à gauche). Le masquage est appliqué avant l'écriture du fichier, le retour base64 et la copie dans le presse-papiers : aucun pixel d'origine n'est conservé.",
        "items": {
            "type": "object",
            "properties": {
                "x": { "type": "integer" },
                "y": { "type": "integer" },
                "width": { "type": "integer", "minimum": 1 },
                "height": { "type": "integer", "minimum": 1 },
                "mode": { "type": "string", "enum": ["pixelate", "black"], "description": "pixelate = mosaïque irréversible (blocs de 16 px), black = noir opaque" }
            },
            "required": ["x", "y", "width", "height", "mode"],
            "additionalProperties": false
        }
    })
}

pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

pub fn tool_defs() -> Vec<ToolDef> {
    vec![
        ToolDef {
            name: "capture_screen",
            description: "Capture l'écran complet (ou un écran donné) et renvoie l'image (PNG par défaut, JPEG en option).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "display": { "type": "integer", "minimum": 1, "description": "Identifiant d'écran (voir list_displays), écran principal par défaut" },
                    "outputDir": { "type": "string", "description": "Dossier de sortie (défaut : ~/Pictures/Captures-MCP)" },
                    "format": { "type": "string", "enum": ["png", "jpeg"], "description": "Format de sortie (défaut : png, sans perte)" },
                    "quality": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Qualité JPEG 1-100 (défaut : 80) ; ignorée si format=png" },
                    "masks": masks_schema()
                },
                "additionalProperties": false
            }),
        },
        ToolDef {
            name: "capture_window",
            description: "Capture une fenêtre précise à partir de son identifiant (voir list_windows).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "windowId": { "type": "integer", "description": "Identifiant de la fenêtre (voir list_windows)" },
                    "outputDir": { "type": "string" },
                    "format": { "type": "string", "enum": ["png", "jpeg"], "description": "Format de sortie (défaut : png, sans perte)" },
                    "quality": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Qualité JPEG 1-100 (défaut : 80) ; ignorée si format=png" },
                    "masks": masks_schema()
                },
                "required": ["windowId"],
                "additionalProperties": false
            }),
        },
        ToolDef {
            name: "capture_region",
            description: "Capture une zone rectangulaire de l'écran (x, y, largeur, hauteur).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "x": { "type": "integer" },
                    "y": { "type": "integer" },
                    "width": { "type": "integer", "minimum": 1 },
                    "height": { "type": "integer", "minimum": 1 },
                    "outputDir": { "type": "string" },
                    "format": { "type": "string", "enum": ["png", "jpeg"], "description": "Format de sortie (défaut : png, sans perte)" },
                    "quality": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Qualité JPEG 1-100 (défaut : 80) ; ignorée si format=png" },
                    "masks": masks_schema()
                },
                "required": ["x", "y", "width", "height"],
                "additionalProperties": false
            }),
        },
        ToolDef {
            name: "capture_interactive",
            description: "Lance une capture interactive : l'utilisateur sélectionne la zone à capturer.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "outputDir": { "type": "string" },
                    "format": { "type": "string", "enum": ["png", "jpeg"], "description": "Format de sortie (défaut : png, sans perte)" },
                    "quality": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Qualité JPEG 1-100 (défaut : 80) ; ignorée si format=png" },
                    "masks": masks_schema()
                },
                "additionalProperties": false
            }),
        },
        ToolDef {
            name: "capture_terminal",
            description: "Renvoie le contenu texte (scrollback) du terminal actif, bien plus léger qu'une image PNG.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "maxLines": { "type": "integer", "minimum": 1, "description": "Nombre maximal de lignes renvoyées (fin du scrollback)" },
                    "outputDir": { "type": "string", "description": "Dossier de sortie (défaut : ~/Pictures/Captures-MCP)" }
                },
                "additionalProperties": false
            }),
        },
        ToolDef {
            name: "list_windows",
            description: "Liste les fenêtres visibles à l'écran avec leurs identifiants (pour capture_window).",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "list_displays",
            description: "Liste les écrans disponibles avec leurs identifiants (pour capture_screen).",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "last_capture",
            description: "Renvoie la dernière capture enregistrée (chemin + image PNG), pour reprendre là où l'on s'est arrêté.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "outputDir": { "type": "string", "description": "Dossier de sortie (défaut : ~/Pictures/Captures-MCP)" }
                },
                "additionalProperties": false
            }),
        },
    ]
}

fn error_result(message: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": format!("Erreur : {message}") }], "isError": true })
}

fn image_result(provider: &dyn CaptureProvider, result: &CaptureResult, label: &str) -> Value {
    // La capture fichier reste le résultat principal ; la copie dans le
    // presse-papiers est un complément en dégradé gracieux (jamais d'erreur
    // bloquante si la plateforme ne la fournit pas).
    let mut note = format!("{label} : {}", result.file_path);
    match provider.copy_to_clipboard(&result.file_path) {
        Ok(()) => note.push_str(" — image copiée dans le presse-papiers"),
        Err(e) => note.push_str(&format!(
            " — copie dans le presse-papiers indisponible ({e})"
        )),
    }
    match fs::read(&result.file_path) {
        Ok(bytes) => json!({
            "content": [
                { "type": "image", "data": base64::engine::general_purpose::STANDARD.encode(bytes), "mimeType": result.mime_type },
                { "type": "text", "text": note }
            ]
        }),
        Err(e) => error_result(&format!("lecture de {} impossible : {e}", result.file_path)),
    }
}

fn text_result(file_path: &str, text: &str, label: &str) -> Value {
    json!({
        "content": [
            { "type": "text", "text": text },
            { "type": "text", "text": format!("{label} : {file_path}") }
        ]
    })
}

fn get_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

fn get_u64(args: &Value, key: &str) -> Option<u64> {
    args.get(key).and_then(|v| v.as_u64())
}

fn get_i64(args: &Value, key: &str) -> Option<i64> {
    args.get(key).and_then(|v| v.as_i64())
}

/// Parse le paramètre optionnel `masks` : tableau de zones
/// `{x, y, width, height, mode}` à masquer de façon irréversible.
fn get_masks(args: &Value) -> Result<Vec<MaskZone>, String> {
    let Some(items) = args.get("masks") else {
        return Ok(Vec::new());
    };
    let Some(items) = items.as_array() else {
        return Err("masks doit être un tableau de zones {x, y, width, height, mode}".to_string());
    };
    let mut zones = Vec::with_capacity(items.len());
    for item in items {
        let x = item.get("x").and_then(|v| v.as_i64());
        let y = item.get("y").and_then(|v| v.as_i64());
        let w = item.get("width").and_then(|v| v.as_u64());
        let h = item.get("height").and_then(|v| v.as_u64());
        let (Some(x), Some(y), Some(w), Some(h)) = (x, y, w, h) else {
            return Err(
                "chaque zone de masks exige x, y, width, height (entiers) et mode".to_string(),
            );
        };
        if w == 0 || h == 0 {
            return Err("width et height des zones de masks doivent être >= 1".to_string());
        }
        let mode = match item.get("mode").and_then(|v| v.as_str()) {
            Some(m) => MaskMode::parse(m).ok_or_else(|| {
                "mode de masquage inconnu : attendu \"pixelate\" ou \"black\"".to_string()
            })?,
            None => {
                return Err(
                    "chaque zone de masks exige un mode (\"pixelate\" ou \"black\")".to_string(),
                )
            }
        };
        let width = u32::try_from(w).map_err(|_| "width de zone trop grand".to_string())?;
        let height = u32::try_from(h).map_err(|_| "height de zone trop grand".to_string())?;
        zones.push(MaskZone {
            rect: Rect {
                x,
                y,
                width,
                height,
            },
            mode,
        });
    }
    Ok(zones)
}

pub fn call_tool(provider: &dyn CaptureProvider, name: &str, args: &Value) -> Value {
    let args = if args.is_object() {
        args
    } else {
        &Value::Object(Default::default())
    };
    let output_dir = get_str(args, "outputDir");
    let format = match get_str(args, "format").as_deref() {
        None => OutputFormat::default(),
        Some(s) => match OutputFormat::parse(s) {
            Some(f) => f,
            None => return error_result("format inconnu : attendu \"png\" ou \"jpeg\""),
        },
    };
    let quality = match get_u64(args, "quality") {
        None => None,
        Some(q) if (1..=100).contains(&q) => Some(q as u8),
        Some(_) => return error_result("quality invalide : entier attendu entre 1 et 100"),
    };
    let masks = match get_masks(args) {
        Ok(m) => m,
        Err(e) => return error_result(&e),
    };
    let options = CaptureOptions {
        output_dir,
        display_id: get_u64(args, "display").map(|v| v as u32),
        format,
        quality,
        masks,
    };

    match name {
        "capture_screen" => match provider.capture_full_screen(&options) {
            Ok(r) => image_result(provider, &r, "Capture d'écran enregistrée"),
            Err(e) => error_result(&e.to_string()),
        },
        "capture_window" => match get_u64(args, "windowId") {
            Some(id) => match provider.capture_window(id, &options) {
                Ok(r) => image_result(provider, &r, "Capture de fenêtre enregistrée"),
                Err(e) => error_result(&e.to_string()),
            },
            None => error_result("argument requis manquant : windowId"),
        },
        "capture_region" => {
            let rect = match (
                get_i64(args, "x"),
                get_i64(args, "y"),
                get_u64(args, "width"),
                get_u64(args, "height"),
            ) {
                (Some(x), Some(y), Some(w), Some(h)) if w > 0 && h > 0 => Rect {
                    x,
                    y,
                    width: w as u32,
                    height: h as u32,
                },
                _ => return error_result("arguments requis invalides : x, y, width, height"),
            };
            match provider.capture_region(rect, &options) {
                Ok(r) => image_result(provider, &r, "Capture de zone enregistrée"),
                Err(e) => error_result(&e.to_string()),
            }
        }
        "capture_interactive" => match provider.capture_interactive(&options) {
            Ok(r) => image_result(provider, &r, "Capture interactive enregistrée"),
            Err(e) => error_result(&e.to_string()),
        },
        "capture_terminal" => {
            let terminal_options = TerminalOptions {
                output_dir: get_str(args, "outputDir"),
                max_lines: args
                    .get("maxLines")
                    .and_then(|v| v.as_u64())
                    .and_then(|v| u32::try_from(v).ok()),
            };
            match provider.capture_terminal_text(&terminal_options) {
                Ok(r) => text_result(&r.file_path, &r.text, "Scrollback du terminal enregistré"),
                Err(e) => error_result(&e.to_string()),
            }
        }
        "list_windows" => match provider.list_windows() {
            Ok(windows) => {
                json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&windows).unwrap_or_default() }] })
            }
            Err(e) => error_result(&e.to_string()),
        },
        "list_displays" => match provider.list_displays() {
            Ok(displays) => {
                json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&displays).unwrap_or_default() }] })
            }
            Err(e) => error_result(&e.to_string()),
        },
        "last_capture" => {
            match capture_core::output::last_capture_path(options.output_dir.as_deref()) {
                Ok(Some(path)) => {
                    let path = path.to_string_lossy().to_string();
                    image_result(
                        provider,
                        &CaptureResult {
                            file_path: path,
                            mime_type: CAPTURE_MIME_TYPE.to_string(),
                        },
                        "Dernière capture",
                    )
                }
                Ok(None) => {
                    let dir =
                        capture_core::output::resolve_output_dir(options.output_dir.as_deref());
                    error_result(&format!("aucune capture trouvée dans {}", dir.display()))
                }
                Err(e) => error_result(&format!("lecture du dossier de sortie impossible : {e}")),
            }
        }
        other => error_result(&format!("outil inconnu : {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capture_core::provider::CaptureError;
    use capture_core::{last_lines, CaptureResult, DisplayInfo, TerminalCapture, WindowInfo};

    const PNG_1PX: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89,
    ];

    struct FakeProvider;

    impl CaptureProvider for FakeProvider {
        fn platform(&self) -> &'static str {
            "fake"
        }
        fn capture_full_screen(&self, o: &CaptureOptions) -> Result<CaptureResult, CaptureError> {
            let path = std::env::temp_dir().join(format!(
                "capture-mcp-test-{}-{}.{}",
                std::process::id(),
                // Nettoie le nom du thread : sur Windows, "tools::tests::foo"
                // contient "::" interdit dans les noms de fichiers (erreur 123).
                std::thread::current()
                    .name()
                    .unwrap_or("test")
                    .replace("::", "__")
                    .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_"),
                o.format.extension()
            ));
            std::fs::write(&path, PNG_1PX).unwrap();
            Ok(CaptureResult {
                file_path: path.to_string_lossy().to_string(),
                mime_type: o.format.mime_type().into(),
            })
        }
        fn capture_window(
            &self,
            _id: u64,
            _o: &CaptureOptions,
        ) -> Result<CaptureResult, CaptureError> {
            Err(CaptureError::Parse("non implémenté".into()))
        }
        fn capture_region(
            &self,
            _r: Rect,
            _o: &CaptureOptions,
        ) -> Result<CaptureResult, CaptureError> {
            Err(CaptureError::Parse("non implémenté".into()))
        }
        fn capture_interactive(&self, _o: &CaptureOptions) -> Result<CaptureResult, CaptureError> {
            Err(CaptureError::Parse("non implémenté".into()))
        }
        fn list_displays(&self) -> Result<Vec<DisplayInfo>, CaptureError> {
            Ok(vec![DisplayInfo {
                id: 1,
                name: "Écran principal".into(),
                width: 2560,
                height: 1440,
                is_main: true,
            }])
        }
        fn list_windows(&self) -> Result<Vec<WindowInfo>, CaptureError> {
            Ok(vec![WindowInfo {
                id: 42,
                title: "Terminal".into(),
                app: "Terminal".into(),
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 800,
                    height: 600,
                },
            }])
        }
        fn open_in_file_manager(&self, _path: &std::path::Path) -> Result<(), CaptureError> {
            Err(CaptureError::Parse("non implémenté".into()))
        }

        fn copy_to_clipboard(&self, _file_path: &str) -> Result<(), CaptureError> {
            Ok(())
        }

        fn capture_terminal_text(
            &self,
            o: &TerminalOptions,
        ) -> Result<TerminalCapture, CaptureError> {
            let brut = "$ cargo test\ntest result: ok\n$ ";
            let text = match o.max_lines {
                Some(m) => last_lines(brut, m as usize),
                None => brut.to_string(),
            };
            Ok(TerminalCapture {
                file_path: "/tmp/capture-terminal-test.txt".into(),
                text,
            })
        }
    }

    #[test]
    fn seven_tools_are_defined() {
        let names: Vec<&str> = tool_defs().iter().map(|t| t.name).collect();
        assert_eq!(
            names,
            vec![
                "capture_screen",
                "capture_window",
                "capture_region",
                "capture_interactive",
                "capture_terminal",
                "list_windows",
                "list_displays",
                "last_capture"
            ]
        );
    }

    #[test]
    fn capture_screen_returns_base64_image() {
        let res = call_tool(&FakeProvider, "capture_screen", &json!({}));
        assert_ne!(res.get("isError"), Some(&json!(true)));
        let content = res["content"].as_array().unwrap();
        assert_eq!(content[0]["type"], "image");
        assert_eq!(content[0]["mimeType"], "image/png");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(content[0]["data"].as_str().unwrap())
            .unwrap();
        assert_eq!(bytes, PNG_1PX);
    }

    #[test]
    fn capture_result_mentions_clipboard_copy() {
        let res = call_tool(&FakeProvider, "capture_screen", &json!({}));
        assert_ne!(res.get("isError"), Some(&json!(true)));
        let text = res["content"][1]["text"].as_str().unwrap();
        assert!(text.contains("presse-papiers"), "texte: {text}");
    }

    #[test]
    fn capture_screen_format_jpeg_returns_jpeg_mime() {
        let res = call_tool(
            &FakeProvider,
            "capture_screen",
            &json!({ "format": "jpeg", "quality": 70 }),
        );
        assert_ne!(res.get("isError"), Some(&json!(true)));
        assert_eq!(res["content"][0]["mimeType"], "image/jpeg");
    }

    #[test]
    fn invalid_format_is_an_error() {
        let res = call_tool(&FakeProvider, "capture_screen", &json!({ "format": "gif" }));
        assert_eq!(res["isError"], true);
        assert!(res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("format inconnu"));
    }

    #[test]
    fn out_of_range_quality_is_an_error() {
        let res = call_tool(
            &FakeProvider,
            "capture_screen",
            &json!({ "format": "jpeg", "quality": 0 }),
        );
        assert_eq!(res["isError"], true);
        assert!(res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("quality"));
    }

    #[test]
    fn capture_tools_expose_format_and_quality() {
        const IMAGE_CAPTURE_TOOLS: [&str; 4] = [
            "capture_screen",
            "capture_window",
            "capture_region",
            "capture_interactive",
        ];
        for t in tool_defs() {
            if IMAGE_CAPTURE_TOOLS.contains(&t.name) {
                let props = t.input_schema["properties"].as_object().unwrap();
                assert!(props.contains_key("format"), "{} sans format", t.name);
                assert!(props.contains_key("quality"), "{} sans quality", t.name);
                assert_eq!(props["format"]["enum"], json!(["png", "jpeg"]));
            }
        }
    }

    #[test]
    fn capture_tools_expose_masks() {
        const IMAGE_CAPTURE_TOOLS: [&str; 4] = [
            "capture_screen",
            "capture_window",
            "capture_region",
            "capture_interactive",
        ];
        for t in tool_defs() {
            if IMAGE_CAPTURE_TOOLS.contains(&t.name) {
                let props = t.input_schema["properties"].as_object().unwrap();
                assert!(props.contains_key("masks"), "{} sans masks", t.name);
                let items = &props["masks"]["items"];
                assert_eq!(
                    items["properties"]["mode"]["enum"],
                    json!(["pixelate", "black"])
                );
                assert_eq!(
                    items["required"],
                    json!(["x", "y", "width", "height", "mode"])
                );
            }
        }
    }

    #[test]
    fn valid_masks_are_accepted() {
        let res = call_tool(
            &FakeProvider,
            "capture_screen",
            &json!({
                "masks": [
                    { "x": 0, "y": 0, "width": 100, "height": 50, "mode": "pixelate" },
                    { "x": 10, "y": 20, "width": 30, "height": 40, "mode": "black" }
                ]
            }),
        );
        assert_ne!(res.get("isError"), Some(&json!(true)));
    }

    #[test]
    fn invalid_mask_mode_is_an_error() {
        let res = call_tool(
            &FakeProvider,
            "capture_screen",
            &json!({ "masks": [ { "x": 0, "y": 0, "width": 10, "height": 10, "mode": "blur" } ] }),
        );
        assert_eq!(res["isError"], true);
        assert!(res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("mode de masquage inconnu"));
    }

    #[test]
    fn mask_missing_mode_is_an_error() {
        let res = call_tool(
            &FakeProvider,
            "capture_screen",
            &json!({ "masks": [ { "x": 0, "y": 0, "width": 10, "height": 10 } ] }),
        );
        assert_eq!(res["isError"], true);
        assert!(res["content"][0]["text"].as_str().unwrap().contains("mode"));
    }

    #[test]
    fn mask_with_zero_size_is_an_error() {
        let res = call_tool(
            &FakeProvider,
            "capture_screen",
            &json!({ "masks": [ { "x": 0, "y": 0, "width": 0, "height": 10, "mode": "black" } ] }),
        );
        assert_eq!(res["isError"], true);
        assert!(res["content"][0]["text"].as_str().unwrap().contains(">= 1"));
    }

    #[test]
    fn masks_not_an_array_is_an_error() {
        let res = call_tool(
            &FakeProvider,
            "capture_screen",
            &json!({ "masks": { "x": 0 } }),
        );
        assert_eq!(res["isError"], true);
    }

    #[test]
    fn list_windows_serializes_json() {
        let res = call_tool(&FakeProvider, "list_windows", &json!({}));
        let text = res["content"][0]["text"].as_str().unwrap();
        let parsed: Vec<WindowInfo> = serde_json::from_str(text).unwrap();
        assert_eq!(parsed[0].id, 42);
    }

    #[test]
    fn provider_error_becomes_is_error() {
        let res = call_tool(&FakeProvider, "capture_window", &json!({ "windowId": 42 }));
        assert_eq!(res["isError"], true);
        assert!(res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("non implémenté"));
    }

    #[test]
    fn missing_required_arg_is_an_error() {
        let res = call_tool(&FakeProvider, "capture_window", &json!({}));
        assert_eq!(res["isError"], true);
        assert!(res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("windowId"));
    }

    #[test]
    fn unknown_tool_is_an_error() {
        let res = call_tool(&FakeProvider, "nope", &json!({}));
        assert_eq!(res["isError"], true);
    }

    #[test]
    fn capture_terminal_returns_text_content() {
        let res = call_tool(&FakeProvider, "capture_terminal", &json!({}));
        assert_ne!(res.get("isError"), Some(&json!(true)));
        let content = res["content"].as_array().unwrap();
        assert_eq!(content[0]["type"], "text");
        assert!(content[0]["text"].as_str().unwrap().contains("cargo test"));
        assert!(content[1]["text"].as_str().unwrap().contains(".txt"));
    }

    #[test]
    fn capture_terminal_honore_max_lines() {
        let res = call_tool(&FakeProvider, "capture_terminal", &json!({ "maxLines": 1 }));
        let text = res["content"][0]["text"].as_str().unwrap();
        assert_eq!(text, "$ ");
    }

    #[test]
    fn last_capture_returns_most_recent_image() {
        let tmp = std::env::temp_dir().join(format!("capture-mcp-last-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("capture-a-20200101-000000.png"), PNG_1PX).unwrap();
        let newest = tmp.join("capture-b-20260101-000000.png");
        std::fs::write(&newest, PNG_1PX).unwrap();
        let res = call_tool(
            &FakeProvider,
            "last_capture",
            &json!({ "outputDir": tmp.to_str().unwrap() }),
        );
        assert_ne!(res.get("isError"), Some(&json!(true)));
        let content = res["content"].as_array().unwrap();
        assert_eq!(content[0]["type"], "image");
        assert_eq!(content[0]["mimeType"], "image/png");
        assert!(content[1]["text"].as_str().unwrap().contains("capture-b-"));
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn last_capture_without_any_capture_is_an_error() {
        let tmp =
            std::env::temp_dir().join(format!("capture-mcp-last-empty-{}", std::process::id()));
        let res = call_tool(
            &FakeProvider,
            "last_capture",
            &json!({ "outputDir": tmp.to_str().unwrap() }),
        );
        assert_eq!(res["isError"], true);
        assert!(res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("aucune capture"));
    }
}
