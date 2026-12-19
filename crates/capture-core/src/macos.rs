use crate::encode::finalize_capture;
use crate::output::{build_capture_file_path, build_output_file_path};
use crate::provider::{CaptureError, CaptureProvider, CaptureResultT};
use crate::types::{
    last_lines, CaptureOptions, CaptureResult, DisplayInfo, OutputFormat, Rect, TerminalCapture,
    TerminalOptions, WindowInfo,
};
use std::process::Command;

pub fn args_for_full_screen(file: &str, display_id: Option<u32>) -> Vec<String> {
    let mut args = vec!["-x".to_string()];
    if let Some(id) = display_id {
        args.push("-D".to_string());
        args.push(id.to_string());
    }
    args.push(file.to_string());
    args
}

pub fn args_for_window(window_id: u64, file: &str) -> Vec<String> {
    vec!["-x".to_string(), format!("-l{window_id}"), file.to_string()]
}

pub fn args_for_region(rect: Rect, file: &str) -> Vec<String> {
    vec![
        "-x".to_string(),
        format!("-R{},{},{},{}", rect.x, rect.y, rect.width, rect.height),
        file.to_string(),
    ]
}

pub fn args_for_interactive(file: &str) -> Vec<String> {
    vec!["-x".to_string(), "-i".to_string(), file.to_string()]
}

/// Script AppleScript qui place le fichier PNG dans le presse-papiers
/// (format `«class PNGf»`, reconnu par le collage natif macOS).
pub fn clipboard_script(file_path: &str) -> String {
    let escaped = file_path.replace('\\', "\\\\").replace('"', "\\\"");
    format!("set the clipboard to (read (POSIX file \"{escaped}\") as «class PNGf»)")
}

/// Scrollback de la fenêtre Terminal.app au premier plan, via AppleScript :
/// la propriété `history` d'une fenêtre Terminal contient tout le texte
/// défilé. Sans fenêtre Terminal ouverte, `osascript` échoue avec une erreur
/// explicite (code de sortie non nul + message sur stderr).
pub fn args_for_terminal_scrollback() -> Vec<String> {
    vec![
        "-e".to_string(),
        "tell application \"Terminal\" to if (count of its windows) > 0 then get history of front window else error \"aucune fenêtre Terminal.app ouverte\"".to_string(),
    ]
}

const LIST_WINDOWS_JXA: &str = r#"
function run() {
  ObjC.import('CoreGraphics');
  ObjC.import('Foundation');
  const opts = $.kCGWindowListOptionOnScreenOnly | $.kCGWindowListExcludeDesktopElements;
  const list = $.CGWindowListCopyWindowInfo(opts, $.kCGNullWindowID);
  const count = list.count;
  const result = [];
  for (let i = 0; i < count; i++) {
    const w = list.objectAtIndex(i);
    const layer = Number(ObjC.unwrap(w.objectForKey('kCGWindowLayer')));
    const alpha = Number(ObjC.unwrap(w.objectForKey('kCGWindowAlpha')));
    if (layer !== 0 || alpha < 0.1) { continue; }
    const title = ObjC.unwrap(w.objectForKey('kCGWindowName'));
    if (!title) { continue; }
    const b = w.objectForKey('kCGWindowBounds');
    result.push({
      id: Number(ObjC.unwrap(w.objectForKey('kCGWindowNumber'))),
      title: String(title),
      app: String(ObjC.unwrap(w.objectForKey('kCGWindowOwnerName'))),
      bounds: {
        x: Number(ObjC.unwrap(b.objectForKey('X'))),
        y: Number(ObjC.unwrap(b.objectForKey('Y'))),
        width: Number(ObjC.unwrap(b.objectForKey('Width'))),
        height: Number(ObjC.unwrap(b.objectForKey('Height')))
      }
    });
  }
  return JSON.stringify(result);
}
"#;

fn run_command(command: &str, args: &[String]) -> CaptureResultT<String> {
    let output = Command::new(command)
        .args(args)
        .output()
        .map_err(CaptureError::Io)?;
    if !output.status.success() {
        return Err(CaptureError::CommandFailed {
            command: command.to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub struct MacOsCaptureProvider;

impl CaptureProvider for MacOsCaptureProvider {
    fn platform(&self) -> &'static str {
        "macos"
    }

    fn capture_full_screen(&self, options: &CaptureOptions) -> CaptureResultT<CaptureResult> {
        // screencapture écrit toujours un PNG (sans perte) ; le JPEG demandé en
        // option est produit par transcodage (voir `encode::finalize_capture`).
        let file =
            build_capture_file_path(options.output_dir.as_deref(), "ecran", OutputFormat::Png)?;
        let args = args_for_full_screen(file.to_str().unwrap_or_default(), options.display_id);
        run_command("screencapture", &args)?;
        finalize_capture(file, options)
    }

    fn capture_window(
        &self,
        window_id: u64,
        options: &CaptureOptions,
    ) -> CaptureResultT<CaptureResult> {
        let file =
            build_capture_file_path(options.output_dir.as_deref(), "fenetre", OutputFormat::Png)?;
        let args = args_for_window(window_id, file.to_str().unwrap_or_default());
        run_command("screencapture", &args)?;
        finalize_capture(file, options)
    }

    fn capture_region(
        &self,
        rect: Rect,
        options: &CaptureOptions,
    ) -> CaptureResultT<CaptureResult> {
        let file =
            build_capture_file_path(options.output_dir.as_deref(), "zone", OutputFormat::Png)?;
        let args = args_for_region(rect, file.to_str().unwrap_or_default());
        run_command("screencapture", &args)?;
        finalize_capture(file, options)
    }

    fn capture_interactive(&self, options: &CaptureOptions) -> CaptureResultT<CaptureResult> {
        let file = build_capture_file_path(
            options.output_dir.as_deref(),
            "selection",
            OutputFormat::Png,
        )?;
        let args = args_for_interactive(file.to_str().unwrap_or_default());
        run_command("screencapture", &args)?;
        finalize_capture(file, options)
    }

    fn list_displays(&self) -> CaptureResultT<Vec<DisplayInfo>> {
        let stdout = run_command(
            "system_profiler",
            &["SPDisplaysDataType".to_string(), "-json".to_string()],
        )?;
        #[derive(serde::Deserialize)]
        struct Profiler {
            #[serde(rename = "SPDisplaysDataType")]
            displays: Vec<DisplaysEntry>,
        }
        #[derive(serde::Deserialize)]
        struct DisplaysEntry {
            #[serde(rename = "spdisplays_ndrvs")]
            ndvs: Vec<Ndv>,
        }
        #[derive(serde::Deserialize)]
        struct Ndv {
            #[serde(rename = "_name")]
            name: Option<String>,
            #[serde(rename = "_spdisplays_pixels_wide")]
            width: Option<u32>,
            #[serde(rename = "_spdisplays_pixels_high")]
            height: Option<u32>,
            spdisplays_main: Option<String>,
        }
        let parsed: Profiler =
            serde_json::from_str(&stdout).map_err(|e| CaptureError::Parse(e.to_string()))?;
        let empty: Vec<Ndv> = Vec::new();
        let entries = parsed.displays.first().map(|d| &d.ndvs).unwrap_or(&empty);
        let displays = entries
            .iter()
            .enumerate()
            .filter(|(_, d)| d.width.is_some() && d.height.is_some())
            .map(|(i, d)| DisplayInfo {
                id: (i + 1) as u32,
                name: d.name.clone().unwrap_or_else(|| format!("Écran {}", i + 1)),
                width: d.width.unwrap_or(0),
                height: d.height.unwrap_or(0),
                is_main: d.spdisplays_main.as_deref() == Some("spdisplays_yes") || i == 0,
            })
            .collect();
        Ok(displays)
    }

    fn list_windows(&self) -> CaptureResultT<Vec<WindowInfo>> {
        let stdout = run_command(
            "osascript",
            &[
                "-l".to_string(),
                "JavaScript".to_string(),
                "-e".to_string(),
                LIST_WINDOWS_JXA.to_string(),
            ],
        )?;
        let windows: Vec<WindowInfo> =
            serde_json::from_str(&stdout).map_err(|e| CaptureError::Parse(e.to_string()))?;
        Ok(windows)
    }

    fn open_in_file_manager(&self, path: &std::path::Path) -> CaptureResultT<()> {
        run_command("open", &[path.to_string_lossy().to_string()])?;
        Ok(())
    }

    fn copy_to_clipboard(&self, file_path: &str) -> CaptureResultT<()> {
        run_command(
            "osascript",
            &["-e".to_string(), clipboard_script(file_path)],
        )?;
        Ok(())
    }

    fn capture_terminal_text(&self, options: &TerminalOptions) -> CaptureResultT<TerminalCapture> {
        let stdout = run_command("osascript", &args_for_terminal_scrollback())?;
        let text = match options.max_lines {
            Some(max) => last_lines(&stdout, max as usize),
            None => stdout,
        };
        let file = build_output_file_path(options.output_dir.as_deref(), "terminal", "txt")?;
        std::fs::write(&file, &text).map_err(CaptureError::Io)?;
        Ok(TerminalCapture {
            file_path: file.to_string_lossy().to_string(),
            text,
        })
    }
}

// Tests macOS exclus sur Windows : les scripts AppleScript testés contiennent
// des chemins Unix (/tmp/...) et des caractères qui peuvent poser problème
// dans les assertions cross-platform.
#[cfg(all(test, not(target_os = "windows")))]
mod tests {
    use super::*;

    #[test]
    fn full_screen_defaults_to_main_display() {
        assert_eq!(
            args_for_full_screen("/tmp/a.png", None),
            vec!["-x", "/tmp/a.png"]
        );
    }

    #[test]
    fn full_screen_with_display() {
        assert_eq!(
            args_for_full_screen("/tmp/a.png", Some(2)),
            vec!["-x", "-D", "2", "/tmp/a.png"]
        );
    }

    #[test]
    fn window_by_id() {
        assert_eq!(
            args_for_window(42, "/tmp/w.png"),
            vec!["-x", "-l42", "/tmp/w.png"]
        );
    }

    #[test]
    fn region_rect() {
        let rect = Rect {
            x: 10,
            y: 20,
            width: 300,
            height: 200,
        };
        assert_eq!(
            args_for_region(rect, "/tmp/r.png"),
            vec!["-x", "-R10,20,300,200", "/tmp/r.png"]
        );
    }

    #[test]
    fn interactive() {
        assert_eq!(
            args_for_interactive("/tmp/i.png"),
            vec!["-x", "-i", "/tmp/i.png"]
        );
    }

    #[test]
    fn clipboard_script_uses_png_class_and_escapes_path() {
        let script = clipboard_script("/tmp/a b\"c\\d.png");
        assert!(script.contains("«class PNGf»"), "script: {script}");
        assert!(
            script.contains("POSIX file \"/tmp/a b\\\"c\\\\d.png\""),
            "script: {script}"
        );
    }

    #[test]
    fn terminal_scrollback_via_osascript_history() {
        let args = args_for_terminal_scrollback();
        assert_eq!(args[0], "-e");
        assert!(args[1].contains("history"));
        assert!(args[1].contains("Terminal"));
    }
}
