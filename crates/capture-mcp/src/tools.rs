use base64::Engine;
use capture_core::{CaptureOptions, CaptureProvider, Rect};
use serde_json::{json, Value};
use std::fs;

pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

pub fn tool_defs() -> Vec<ToolDef> {
    vec![
        ToolDef {
            name: "capture_screen",
            description: "Capture l'écran complet (ou un écran donné) et renvoie l'image PNG.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "display": { "type": "integer", "minimum": 1, "description": "Identifiant d'écran (voir list_displays), écran principal par défaut" },
                    "outputDir": { "type": "string", "description": "Dossier de sortie (défaut : ~/Pictures/Captures-MCP)" }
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
                    "outputDir": { "type": "string" }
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
                    "outputDir": { "type": "string" }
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
                    "outputDir": { "type": "string" }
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

fn image_result(file_path: &str, mime_type: &str, label: &str) -> Value {
    match fs::read(file_path) {
        Ok(bytes) => json!({
            "content": [
                { "type": "image", "data": base64::engine::general_purpose::STANDARD.encode(bytes), "mimeType": mime_type },
                { "type": "text", "text": format!("{label} : {file_path}") }
            ]
        }),
        Err(e) => error_result(&format!("lecture de {file_path} impossible : {e}")),
    }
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

pub fn call_tool(provider: &dyn CaptureProvider, name: &str, args: &Value) -> Value {
    let args = if args.is_object() {
        args
    } else {
        &Value::Object(Default::default())
    };
    let output_dir = get_str(args, "outputDir");
    let options = CaptureOptions {
        output_dir,
        display_id: get_u64(args, "display").map(|v| v as u32),
    };

    match name {
        "capture_screen" => match provider.capture_full_screen(&options) {
            Ok(r) => image_result(&r.file_path, &r.mime_type, "Capture d'écran enregistrée"),
            Err(e) => error_result(&e.to_string()),
        },
        "capture_window" => match get_u64(args, "windowId") {
            Some(id) => match provider.capture_window(id, &options) {
                Ok(r) => image_result(&r.file_path, &r.mime_type, "Capture de fenêtre enregistrée"),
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
                Ok(r) => image_result(&r.file_path, &r.mime_type, "Capture de zone enregistrée"),
                Err(e) => error_result(&e.to_string()),
            }
        }
        "capture_interactive" => match provider.capture_interactive(&options) {
            Ok(r) => image_result(
                &r.file_path,
                &r.mime_type,
                "Capture interactive enregistrée",
            ),
            Err(e) => error_result(&e.to_string()),
        },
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
        "last_capture" => match capture_core::output::latest_capture(options.output_dir.as_deref())
        {
            Ok(Some(path)) => {
                let mime = match path.extension().and_then(|e| e.to_str()) {
                    Some("png") => "image/png",
                    _ => "application/octet-stream",
                };
                image_result(&path.to_string_lossy(), mime, "Dernière capture")
            }
            Ok(None) => error_result("aucune capture trouvée dans le dossier de sortie"),
            Err(e) => error_result(&e.to_string()),
        },
        other => error_result(&format!("outil inconnu : {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capture_core::provider::CaptureError;
    use capture_core::{CaptureResult, DisplayInfo, WindowInfo};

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
        fn capture_full_screen(&self, _o: &CaptureOptions) -> Result<CaptureResult, CaptureError> {
            let path =
                std::env::temp_dir().join(format!("capture-mcp-test-{}.png", std::process::id()));
            std::fs::write(&path, PNG_1PX).unwrap();
            Ok(CaptureResult {
                file_path: path.to_string_lossy().to_string(),
                mime_type: "image/png".into(),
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
    fn last_capture_returns_latest_image() {
        let dir = std::env::temp_dir().join(format!("capture-mcp-latest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("capture-ecran-20260105-090703.png");
        std::fs::write(&file, PNG_1PX).unwrap();
        let res = call_tool(
            &FakeProvider,
            "last_capture",
            &json!({ "outputDir": dir.to_str().unwrap() }),
        );
        assert_ne!(res.get("isError"), Some(&json!(true)));
        let content = res["content"].as_array().unwrap();
        assert_eq!(content[0]["type"], "image");
        assert_eq!(content[0]["mimeType"], "image/png");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(content[0]["data"].as_str().unwrap())
            .unwrap();
        assert_eq!(bytes, PNG_1PX);
        assert!(content[1]["text"]
            .as_str()
            .unwrap()
            .contains("capture-ecran-"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn last_capture_without_any_capture_is_an_error() {
        let dir = std::env::temp_dir().join(format!("capture-mcp-vide-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let res = call_tool(
            &FakeProvider,
            "last_capture",
            &json!({ "outputDir": dir.to_str().unwrap() }),
        );
        assert_eq!(res["isError"], true);
        assert!(res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("aucune capture"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
