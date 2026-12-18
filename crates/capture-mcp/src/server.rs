use crate::tools::{call_tool, tool_defs};
use capture_core::CaptureProvider;
use serde_json::{json, Value};

pub const PROTOCOL_VERSION: &str = "2025-06-18";
pub const SERVER_NAME: &str = "capture-mcp";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

fn response(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn initialize_result(msg: &Value) -> Value {
    let requested = msg
        .get("params")
        .and_then(|p| p.get("protocolVersion"))
        .and_then(|v| v.as_str());
    json!({
        "protocolVersion": requested.unwrap_or(PROTOCOL_VERSION),
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": SERVER_NAME, "version": SERVER_VERSION }
    })
}

fn tools_list_result() -> Value {
    let tools: Vec<Value> = tool_defs()
        .iter()
        .map(|t| json!({ "name": t.name, "description": t.description, "inputSchema": t.input_schema }))
        .collect();
    json!({ "tools": tools })
}

pub fn handle_message(line: &str, provider: &dyn CaptureProvider) -> Option<String> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => {
            return Some(error_response(Value::Null, -32700, "Parse error").to_string());
        }
    };
    let id = match msg.get("id") {
        Some(id) if !id.is_null() => id.clone(),
        _ => return None,
    };
    let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let result = match method {
        "initialize" => initialize_result(&msg),
        "ping" => json!({}),
        "tools/list" => tools_list_result(),
        "tools/call" => {
            let params = msg.get("params").cloned().unwrap_or(Value::Null);
            let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            call_tool(provider, name, &arguments)
        }
        _ => return Some(error_response(id, -32601, "Method not found").to_string()),
    };
    Some(response(id, result).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use capture_core::provider::CaptureError;
    use capture_core::{CaptureOptions, CaptureResult, DisplayInfo, Rect, WindowInfo};

    struct FakeProvider;

    impl CaptureProvider for FakeProvider {
        fn platform(&self) -> &'static str {
            "fake"
        }
        fn capture_full_screen(&self, _o: &CaptureOptions) -> Result<CaptureResult, CaptureError> {
            Err(CaptureError::Parse(
                "capture indisponible sur cette plateforme".into(),
            ))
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
                name: "Main".into(),
                width: 2560,
                height: 1440,
                is_main: true,
            }])
        }
        fn list_windows(&self) -> Result<Vec<WindowInfo>, CaptureError> {
            Ok(vec![WindowInfo {
                id: 7,
                title: "Code".into(),
                app: "Code".into(),
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
            }])
        }
        fn open_in_file_manager(&self, _path: &std::path::Path) -> Result<(), CaptureError> {
            Err(CaptureError::Parse("non implémenté".into()))
        }
    }

    #[test]
    fn initialize_handshake() {
        let line = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"0.0.1"}}}"#;
        let out = handle_message(line, &FakeProvider).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(v["result"]["serverInfo"]["name"], "capture-mcp");
        assert!(v["result"]["capabilities"]["tools"].is_object());
    }

    #[test]
    fn notifications_get_no_response() {
        let line = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        assert!(handle_message(line, &FakeProvider).is_none());
    }

    #[test]
    fn tools_list_returns_eight_tools() {
        let line = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
        let out = handle_message(line, &FakeProvider).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        let names: Vec<&str> = v["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(names.len(), 8);
        assert!(names.contains(&"capture_screen"));
        assert!(names.contains(&"capture_terminal"));
        assert!(names.contains(&"last_capture"));
    }

    #[test]
    fn tools_call_list_windows() {
        let line = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_windows","arguments":{}}}"#;
        let out = handle_message(line, &FakeProvider).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert!(v["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("Code"));
    }

    #[test]
    fn tools_call_provider_error_is_reported() {
        let line = r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"capture_screen","arguments":{}}}"#;
        let out = handle_message(line, &FakeProvider).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["result"]["isError"], true);
    }

    #[test]
    fn unknown_method_is_method_not_found() {
        let line = r#"{"jsonrpc":"2.0","id":9,"method":"resources/list"}"#;
        let out = handle_message(line, &FakeProvider).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["error"]["code"], -32601);
    }

    #[test]
    fn invalid_json_is_parse_error() {
        let out = handle_message("pas du json", &FakeProvider).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["error"]["code"], -32700);
    }
}
