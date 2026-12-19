use crate::encode::finalize_capture;
use crate::output::{build_capture_file_path, build_output_file_path};
use crate::provider::{CaptureError, CaptureProvider, CaptureResultT};
use crate::types::{
    last_lines, parse_rect_output, CaptureOptions, CaptureResult, DisplayInfo, OutputFormat, Rect,
    TerminalCapture, TerminalOptions, WindowInfo, CAPTURE_MIME_TYPE,
};
use std::path::Path;
use std::process::{Command, Stdio};

/// Programme externe utilisé pour pousser le PNG dans le presse-papiers
/// selon la session (xclip sous X11, wl-copy sous Wayland).
fn clipboard_program(session: Session) -> &'static str {
    match session {
        Session::X11 => "xclip",
        Session::Wayland => "wl-copy",
    }
}

/// Sélecteur de zone interactif externe selon la session : `slop` sous X11,
/// `slurp` sous Wayland (compositeurs wlroots, comme le screencopy).
///
/// Les deux acceptent `-f` pour imprimer la géométrie choisie ; on demande le
/// format « %x %y %w %h » (quatre nombres séparés par des espaces, coordonnées
/// globales) pour un parsing trivial et robuste aux coordonnées négatives.
fn selector_program(session: Session) -> (&'static str, &'static str) {
    match session {
        Session::X11 => ("slop", "%x %y %w %h"),
        Session::Wayland => ("slurp", "%x %y %w %h"),
    }
}

/// Lance le sélecteur interactif de la session et renvoie la zone choisie en
/// coordonnées globales de l'écran.
///
/// Erreurs explicites (pas de panique) : sélecteur non installé, sélecteur
/// qui échoue (ex. compositeur sans protocole de sélection), ou sélection
/// annulée par l'utilisateur (sortie vide).
fn select_region_interactive(session: Session) -> CaptureResultT<Rect> {
    let (program, format) = selector_program(session);
    let output = Command::new(program)
        .args(["-f", format])
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                CaptureError::Parse(format!(
                    "sélecteur interactif « {program} » introuvable : l'installer pour la \
                     sélection manuelle (paquet {program}), ou utiliser capture_region"
                ))
            } else {
                CaptureError::Io(e)
            }
        })?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if let Some(rect) = parse_rect_output(&stdout) {
        return Ok(rect);
    }
    if !output.status.success() {
        return Err(CaptureError::CommandFailed {
            command: program.to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Err(CaptureError::Parse(
        "sélection interactive annulée par l'utilisateur (aucune zone choisie)".to_string(),
    ))
}

fn copy_to_clipboard_cmd(session: Session, file_path: &str) -> CaptureResultT<()> {
    let program = clipboard_program(session);
    let (args, stdin_file): (Vec<&str>, Option<&str>) = match session {
        Session::X11 => (
            vec![
                "-selection",
                "clipboard",
                "-t",
                CAPTURE_MIME_TYPE,
                "-i",
                file_path,
            ],
            None,
        ),
        Session::Wayland => (vec!["-t", CAPTURE_MIME_TYPE], Some(file_path)),
    };
    let mut cmd = Command::new(program);
    cmd.args(&args);
    if let Some(path) = stdin_file {
        cmd.stdin(Stdio::from(
            std::fs::File::open(path).map_err(CaptureError::Io)?,
        ));
    }
    let output = cmd.output().map_err(CaptureError::Io)?;
    if !output.status.success() {
        return Err(CaptureError::CommandFailed {
            command: program.to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(())
}

/// Exécute une commande système et renvoie sa sortie standard (texte).
fn run_command(command: &str, args: &[String]) -> CaptureResultT<String> {
    let output = std::process::Command::new(command)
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

/// Arguments de `tmux capture-pane -p` : `-S -` capture tout le scrollback,
/// `-S -N` seulement les N dernières lignes. `-t <pane>` cible le pane
/// courant (variable `TMUX_PANE`) quand elle est connue.
pub fn args_for_tmux_capture_pane(max_lines: Option<u32>, pane: Option<&str>) -> Vec<String> {
    let mut args = vec![
        "capture-pane".to_string(),
        "-p".to_string(),
        "-S".to_string(),
    ];
    match max_lines {
        Some(n) => args.push(format!("-{n}")),
        None => args.push("-".to_string()),
    }
    if let Some(pane) = pane {
        args.push("-t".to_string());
        args.push(pane.to_string());
    }
    args
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Session {
    Wayland,
    X11,
}

fn session_from_env(xdg_session_type: Option<&str>, wayland_display: bool) -> Session {
    match xdg_session_type {
        Some("wayland") => Session::Wayland,
        Some("x11") => Session::X11,
        _ if wayland_display => Session::Wayland,
        _ => Session::X11,
    }
}

fn detect_session() -> Session {
    session_from_env(
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").is_some(),
    )
}

fn bgra_to_rgba(src: &[u8], bpp: usize) -> Vec<u8> {
    let bpp = bpp.max(1);
    let mut out = Vec::with_capacity(src.len() / bpp * 4);
    for px in src.chunks_exact(bpp) {
        match bpp {
            4 => out.extend_from_slice(&[px[2], px[1], px[0], 255]),
            3 => out.extend_from_slice(&[px[2], px[1], px[0], 255]),
            _ => out.extend_from_slice(&[px[0], px[0], px[0], 255]),
        }
    }
    out
}

fn crop_rgba(
    src: &[u8],
    stride: usize,
    rect: Rect,
    src_w: u32,
    src_h: u32,
) -> Option<(Vec<u8>, u32, u32)> {
    let x0 = rect.x.max(0) as u32;
    let y0 = rect.y.max(0) as u32;
    let x1 = (rect.x + rect.width as i64).clamp(0, src_w as i64) as u32;
    let y1 = (rect.y + rect.height as i64).clamp(0, src_h as i64) as u32;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let w = (x1 - x0) as usize;
    let h = (y1 - y0) as usize;
    let mut out = vec![0u8; w * h * 4];
    for row in 0..h {
        let src_off = (y0 as usize + row) * stride + x0 as usize * 4;
        let dst_off = row * w * 4;
        out[dst_off..dst_off + w * 4].copy_from_slice(&src[src_off..src_off + w * 4]);
    }
    Some((out, w as u32, h as u32))
}

fn write_png_rgba(file: &Path, width: u32, height: u32, rgba: &[u8]) -> CaptureResultT<()> {
    let out = std::fs::File::create(file).map_err(CaptureError::Io)?;
    let mut encoder = png::Encoder::new(out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| CaptureError::Parse(e.to_string()))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| CaptureError::Parse(e.to_string()))?;
    Ok(())
}

fn finish(
    file: &Path,
    width: u32,
    height: u32,
    rgba: &[u8],
    options: &CaptureOptions,
) -> CaptureResultT<CaptureResult> {
    // Le PNG (sans perte) est toujours écrit d'abord ; le JPEG demandé en option
    // est produit par transcodage (voir `encode::finalize_capture`).
    write_png_rgba(file, width, height, rgba)?;
    finalize_capture(file.to_path_buf(), options.format, options.quality)
}

fn clamp_to_i16(v: i64) -> i16 {
    v.clamp(i16::MIN as i64, i16::MAX as i64) as i16
}

fn clamp_to_u16(v: i64) -> u16 {
    v.clamp(0, u16::MAX as i64) as u16
}

mod x11_impl {
    use super::*;
    use x11rb::connection::{Connection, RequestConnection};
    use x11rb::protocol::randr::{self, ConnectionExt as _};
    use x11rb::protocol::xproto::{self, AtomEnum, ConnectionExt as _, ImageFormat};

    struct Monitor {
        x: i64,
        y: i64,
        width: u32,
        height: u32,
        primary: bool,
        name: String,
    }

    pub struct X11Session {
        conn: x11rb::rust_connection::RustConnection,
        root: xproto::Window,
        monitors: Vec<Monitor>,
    }

    fn err<E: std::fmt::Display>(e: E) -> CaptureError {
        CaptureError::Parse(e.to_string())
    }

    fn atom(conn: &x11rb::rust_connection::RustConnection, name: &[u8]) -> CaptureResultT<u32> {
        let reply = conn
            .intern_atom(false, name)
            .map_err(err)?
            .reply()
            .map_err(err)?;
        Ok(reply.atom)
    }

    fn enum_monitors(
        conn: &x11rb::rust_connection::RustConnection,
        root: xproto::Window,
    ) -> CaptureResultT<Vec<Monitor>> {
        let has_randr = conn
            .extension_information(randr::X11_EXTENSION_NAME)
            .map_err(err)?
            .is_some();
        if has_randr {
            if let Ok(reply) = conn.randr_get_monitors(root, true).map_err(err)?.reply() {
                let mut out = Vec::new();
                for m in reply.monitors {
                    let name = conn
                        .get_atom_name(m.name)
                        .map_err(err)?
                        .reply()
                        .map(|r| String::from_utf8_lossy(&r.name).to_string())
                        .unwrap_or_else(|_| format!("Écran {}", out.len() + 1));
                    out.push(Monitor {
                        x: m.x as i64,
                        y: m.y as i64,
                        width: m.width as u32,
                        height: m.height as u32,
                        primary: m.primary,
                        name,
                    });
                }
                if !out.is_empty() {
                    return Ok(out);
                }
            }
        }
        let screen = &conn.setup().roots[0];
        Ok(vec![Monitor {
            x: 0,
            y: 0,
            width: screen.width_in_pixels as u32,
            height: screen.height_in_pixels as u32,
            primary: true,
            name: "Écran 1".to_string(),
        }])
    }

    pub fn connect() -> CaptureResultT<X11Session> {
        let (conn, screen_num) = x11rb::connect(None)
            .map_err(|e| CaptureError::Parse(format!("connexion X11 impossible : {e}")))?;
        let root = conn.setup().roots[screen_num].root;
        let monitors = enum_monitors(&conn, root)?;
        Ok(X11Session {
            conn,
            root,
            monitors,
        })
    }

    fn pick_monitor(monitors: &[Monitor], display_id: Option<u32>) -> CaptureResultT<&Monitor> {
        match display_id {
            Some(id) => monitors
                .get((id.saturating_sub(1)) as usize)
                .ok_or_else(|| CaptureError::Parse(format!("écran {id} inconnu"))),
            None => monitors
                .iter()
                .find(|m| m.primary)
                .or(monitors.first())
                .ok_or_else(|| CaptureError::Parse("aucun écran détecté".to_string())),
        }
    }

    fn grab(
        sess: &X11Session,
        x: i64,
        y: i64,
        width: u32,
        height: u32,
    ) -> CaptureResultT<(Vec<u8>, u32, u32, usize)> {
        if width == 0 || height == 0 {
            return Err(CaptureError::Parse("zone de capture vide".to_string()));
        }
        let reply = sess
            .conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                sess.root,
                clamp_to_i16(x),
                clamp_to_i16(y),
                clamp_to_u16(width as i64),
                clamp_to_u16(height as i64),
                u32::MAX,
            )
            .map_err(err)?
            .reply()
            .map_err(|e| CaptureError::Parse(format!("GetImage : {e}")))?;
        let w = clamp_to_u16(width as i64) as u32;
        let h = clamp_to_u16(height as i64) as u32;
        let px = (w as usize) * (h as usize);
        let bpp = reply.data.len().checked_div(px).unwrap_or(4);
        Ok((reply.data, w, h, bpp))
    }

    pub fn capture_full_screen(options: &CaptureOptions) -> CaptureResultT<CaptureResult> {
        let file =
            build_capture_file_path(options.output_dir.as_deref(), "ecran", OutputFormat::Png)?;
        let sess = connect()?;
        let mon = pick_monitor(&sess.monitors, options.display_id)?;
        let (data, w, h, bpp) = grab(&sess, mon.x, mon.y, mon.width, mon.height)?;
        let rgba = bgra_to_rgba(&data, bpp);
        finish(&file, w, h, &rgba, options)
    }

    pub fn capture_region(rect: Rect, options: &CaptureOptions) -> CaptureResultT<CaptureResult> {
        let file =
            build_capture_file_path(options.output_dir.as_deref(), "zone", OutputFormat::Png)?;
        let sess = connect()?;
        let mon = sess
            .monitors
            .iter()
            .find(|m| {
                rect.x >= m.x
                    && rect.x < m.x + m.width as i64
                    && rect.y >= m.y
                    && rect.y < m.y + m.height as i64
            })
            .ok_or_else(|| {
                CaptureError::Parse("origine de la région hors de tout écran".to_string())
            })?;
        let _ = mon;
        let (data, w, h, bpp) = grab(&sess, rect.x, rect.y, rect.width, rect.height)?;
        let rgba = bgra_to_rgba(&data, bpp);
        finish(&file, w, h, &rgba, options)
    }

    pub fn capture_window(
        window_id: u64,
        options: &CaptureOptions,
    ) -> CaptureResultT<CaptureResult> {
        let file =
            build_capture_file_path(options.output_dir.as_deref(), "fenetre", OutputFormat::Png)?;
        let sess = connect()?;
        let win = window_id as u32;
        let geo = sess
            .conn
            .get_geometry(win)
            .map_err(err)?
            .reply()
            .map_err(|_| CaptureError::Parse(format!("fenêtre {window_id} inexistante")))?;
        let pos = sess
            .conn
            .translate_coordinates(win, sess.root, geo.x, geo.y)
            .map_err(err)?
            .reply()
            .map_err(err)?;
        let (data, w, h, bpp) = grab(
            &sess,
            pos.dst_x as i64,
            pos.dst_y as i64,
            geo.width as u32,
            geo.height as u32,
        )?;
        let rgba = bgra_to_rgba(&data, bpp);
        finish(&file, w, h, &rgba, options)
    }

    pub fn list_displays() -> CaptureResultT<Vec<DisplayInfo>> {
        let sess = connect()?;
        Ok(sess
            .monitors
            .iter()
            .enumerate()
            .map(|(i, m)| DisplayInfo {
                id: (i + 1) as u32,
                name: m.name.clone(),
                width: m.width,
                height: m.height,
                is_main: m.primary || i == 0,
            })
            .collect())
    }

    fn window_property(
        conn: &x11rb::rust_connection::RustConnection,
        win: xproto::Window,
        prop: u32,
        ty: u32,
    ) -> Option<String> {
        let reply = conn
            .get_property(false, win, prop, ty, 0, 1024)
            .ok()?
            .reply()
            .ok()?;
        if reply.value.is_empty() {
            None
        } else {
            Some(String::from_utf8_lossy(&reply.value).to_string())
        }
    }

    pub fn list_windows() -> CaptureResultT<Vec<WindowInfo>> {
        let sess = connect()?;
        let conn = &sess.conn;
        let net_wm_name = atom(conn, b"_NET_WM_NAME")?;
        let net_wm_pid = atom(conn, b"_NET_WM_PID")?;
        let any = u32::from(AtomEnum::ANY);
        let tree = conn
            .query_tree(sess.root)
            .map_err(err)?
            .reply()
            .map_err(err)?;
        let mut out = Vec::new();
        for win in tree.children {
            let title = window_property(conn, win, net_wm_name, any)
                .or_else(|| window_property(conn, win, u32::from(AtomEnum::WM_NAME), any))
                .unwrap_or_default();
            if title.trim().is_empty() {
                continue;
            }
            let Ok(geo) = conn.get_geometry(win).map_err(err)?.reply() else {
                continue;
            };
            let pos = conn
                .translate_coordinates(win, sess.root, geo.x, geo.y)
                .map_err(err)?
                .reply()
                .map_err(err)?;
            let app = window_property(conn, win, net_wm_pid, u32::from(AtomEnum::CARDINAL))
                .and_then(|s| s.trim().parse::<u32>().ok())
                .and_then(|pid| {
                    std::fs::read_to_string(format!("/proc/{pid}/comm"))
                        .ok()
                        .map(|c| c.trim().to_string())
                })
                .unwrap_or_default();
            out.push(WindowInfo {
                id: win as u64,
                title,
                app,
                bounds: Rect {
                    x: pos.dst_x as i64,
                    y: pos.dst_y as i64,
                    width: geo.width as u32,
                    height: geo.height as u32,
                },
            });
        }
        Ok(out)
    }
}

mod wayland_impl {
    use super::*;
    use std::io::{Read, Seek, SeekFrom};
    use std::os::fd::{AsFd, FromRawFd};
    use wayland_client::protocol::{
        wl_buffer, wl_display, wl_output, wl_registry, wl_shm, wl_shm_pool,
    };
    use wayland_client::{
        globals::{registry_queue_init, GlobalListContents},
        Connection, Dispatch, QueueHandle, WEnum,
    };
    use wayland_protocols_wlr::screencopy::v1::client::{
        zwlr_screencopy_frame_v1, zwlr_screencopy_manager_v1,
    };

    #[derive(Clone)]
    struct OutputInfo {
        output: wl_output::WlOutput,
        name: String,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    }

    struct PendingFrame {
        frame: zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1,
        buffer: Option<(wl_shm::Format, u32, u32, u32)>,
        shm_file: Option<std::fs::File>,
        ready: bool,
        failed: bool,
    }

    struct State {
        outputs: Vec<OutputInfo>,
        shm: Option<wl_shm::WlShm>,
        manager: Option<zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1>,
        pending: Option<PendingFrame>,
        fatal: Option<String>,
    }

    impl State {
        fn new() -> Self {
            State {
                outputs: Vec::new(),
                shm: None,
                manager: None,
                pending: None,
                fatal: None,
            }
        }

        fn check(&self) -> CaptureResultT<()> {
            if let Some(msg) = &self.fatal {
                return Err(CaptureError::Parse(msg.clone()));
            }
            Ok(())
        }
    }

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
        fn event(
            state: &mut Self,
            registry: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                name,
                interface,
                version,
            } = event
            {
                match interface.as_str() {
                    "wl_output" => {
                        let output: wl_output::WlOutput =
                            registry.bind(name, version.min(4), qh, ());
                        state.outputs.push(OutputInfo {
                            output,
                            name: format!("wl_output-{name}"),
                            x: 0,
                            y: 0,
                            width: 0,
                            height: 0,
                        });
                    }
                    "wl_shm" => {
                        state.shm = Some(registry.bind(name, version.min(1), qh, ()));
                    }
                    "zwlr_screencopy_manager_v1" => {
                        state.manager = Some(registry.bind(name, version.min(3), qh, ()));
                    }
                    _ => {}
                }
            }
        }
    }

    impl Dispatch<wl_display::WlDisplay, ()> for State {
        fn event(
            state: &mut Self,
            _: &wl_display::WlDisplay,
            event: wl_display::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_display::Event::Error { message, .. } = event {
                state.fatal = Some(format!("Wayland : {message}"));
            }
        }
    }

    impl Dispatch<wl_output::WlOutput, ()> for State {
        fn event(
            state: &mut Self,
            output: &wl_output::WlOutput,
            event: wl_output::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let Some(info) = state.outputs.iter_mut().find(|o| o.output == *output) {
                match event {
                    wl_output::Event::Geometry {
                        x, y, make, model, ..
                    } => {
                        info.x = x;
                        info.y = y;
                        let label = format!("{} {}", make, model).trim().to_string();
                        if !label.is_empty() {
                            info.name = label;
                        }
                    }
                    wl_output::Event::Mode {
                        flags: WEnum::Value(m),
                        width,
                        height,
                        ..
                    } if m.contains(wl_output::Mode::Current) => {
                        info.width = width as u32;
                        info.height = height as u32;
                    }
                    wl_output::Event::Name { name } => info.name = name,
                    _ => {}
                }
            }
        }
    }

    impl Dispatch<wl_shm::WlShm, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_shm::WlShm,
            _: wl_shm::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
            _: zwlr_screencopy_manager_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_shm_pool::WlShmPool, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_shm_pool::WlShmPool,
            _: wl_shm_pool::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_buffer::WlBuffer, ()> for State {
        fn event(
            _: &mut Self,
            buffer: &wl_buffer::WlBuffer,
            event: wl_buffer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let wl_buffer::Event::Release = event {
                buffer.destroy();
            }
        }
    }

    fn create_shm_file(size: i64) -> CaptureResultT<std::fs::File> {
        let fd = unsafe { libc::memfd_create(c"mwl-shot-shm".as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return Err(CaptureError::Parse(format!(
                "memfd_create a échoué : {}",
                std::io::Error::last_os_error()
            )));
        }
        let file = unsafe { std::fs::File::from_raw_fd(fd) };
        file.set_len(size as u64).map_err(CaptureError::Io)?;
        Ok(file)
    }

    impl Dispatch<zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1, ()> for State {
        fn event(
            state: &mut Self,
            frame: &zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1,
            event: zwlr_screencopy_frame_v1::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            let Some(pending) = state.pending.as_mut() else {
                return;
            };
            if pending.frame != *frame {
                return;
            }
            match event {
                zwlr_screencopy_frame_v1::Event::Buffer {
                    format,
                    width,
                    height,
                    stride,
                } => {
                    let WEnum::Value(format) = format else {
                        state.fatal = Some("format de buffer inconnu".to_string());
                        return;
                    };
                    pending.buffer = Some((format, width, height, stride));
                    if let Some(shm) = state.shm.clone() {
                        let (format, w, h, stride) = pending.buffer.unwrap();
                        let size = stride as i64 * h as i64;
                        match create_shm_file(size) {
                            Ok(file) => {
                                let pool = shm.create_pool(file.as_fd(), size as i32, qh, ());
                                let buffer = pool.create_buffer(
                                    0,
                                    w as i32,
                                    h as i32,
                                    stride as i32,
                                    format,
                                    qh,
                                    (),
                                );
                                frame.copy(&buffer);
                                pending.shm_file = Some(file);
                                pool.destroy();
                            }
                            Err(e) => {
                                state.fatal = Some(e.to_string());
                            }
                        }
                    }
                }
                zwlr_screencopy_frame_v1::Event::Ready { .. } => {
                    pending.ready = true;
                }
                zwlr_screencopy_frame_v1::Event::Failed => {
                    pending.failed = true;
                }
                _ => {}
            }
        }
    }

    struct WaylandSession {
        event_queue: wayland_client::EventQueue<State>,
        state: State,
    }

    fn connect() -> CaptureResultT<WaylandSession> {
        let conn = Connection::connect_to_env().map_err(|e| {
            CaptureError::Parse(format!(
                "connexion Wayland impossible (WAYLAND_DISPLAY) : {e}"
            ))
        })?;
        let (_globals, mut event_queue) = registry_queue_init::<State>(&conn)
            .map_err(|e| CaptureError::Parse(format!("registre Wayland : {e}")))?;
        let mut state = State::new();
        event_queue
            .roundtrip(&mut state)
            .map_err(|e| CaptureError::Parse(e.to_string()))?;
        state.check()?;
        if state.outputs.is_empty() {
            return Err(CaptureError::Parse(
                "aucun wl_output détecté sur ce compositeur".to_string(),
            ));
        }
        Ok(WaylandSession { event_queue, state })
    }

    fn pick_output(
        outputs: &[OutputInfo],
        display_id: Option<u32>,
        origin: Option<(i64, i64)>,
    ) -> CaptureResultT<&OutputInfo> {
        if let Some(id) = display_id {
            return outputs
                .get((id.saturating_sub(1)) as usize)
                .ok_or_else(|| CaptureError::Parse(format!("écran {id} inconnu")));
        }
        if let Some((x, y)) = origin {
            if let Some(o) = outputs.iter().find(|o| {
                x >= o.x as i64
                    && x < o.x as i64 + o.width as i64
                    && y >= o.y as i64
                    && y < o.y as i64 + o.height as i64
            }) {
                return Ok(o);
            }
        }
        outputs
            .first()
            .ok_or_else(|| CaptureError::Parse("aucun écran détecté".to_string()))
    }

    fn capture_output(
        sess: &mut WaylandSession,
        out: &OutputInfo,
    ) -> CaptureResultT<(Vec<u8>, u32, u32, usize)> {
        let manager = sess.state.manager.clone().ok_or_else(|| {
            CaptureError::Parse(
                "ce compositeur ne fournit pas zwlr_screencopy_manager_v1 (wlroots requis) : capture Wayland indisponible"
                    .to_string(),
            )
        })?;
        let qh = sess.event_queue.handle();
        let frame = manager.capture_output(0, &out.output, &qh, ());
        sess.state.pending = Some(PendingFrame {
            frame: frame.clone(),
            buffer: None,
            shm_file: None,
            ready: false,
            failed: false,
        });
        sess.event_queue
            .roundtrip(&mut sess.state)
            .map_err(|e| CaptureError::Parse(e.to_string()))?;
        sess.event_queue
            .roundtrip(&mut sess.state)
            .map_err(|e| CaptureError::Parse(e.to_string()))?;
        sess.state.check()?;
        let pending =
            sess.state.pending.take().ok_or_else(|| {
                CaptureError::Parse("aucune frame reçue du screencopy".to_string())
            })?;
        if pending.failed {
            return Err(CaptureError::Parse(
                "la copie d'écran a échoué côté compositeur".to_string(),
            ));
        }
        if !pending.ready {
            return Err(CaptureError::Parse(
                "frame screencopy jamais prête (timeout)".to_string(),
            ));
        }
        let (format, w, h, stride) = pending
            .buffer
            .ok_or_else(|| CaptureError::Parse("événement buffer manquant".to_string()))?;
        let bpp = match format {
            wl_shm::Format::Argb8888 | wl_shm::Format::Xrgb8888 => 4,
            _ => 4,
        };
        let mut file = pending
            .shm_file
            .ok_or_else(|| CaptureError::Parse("pool shm manquant".to_string()))?;
        let mut data = Vec::new();
        file.seek(SeekFrom::Start(0)).map_err(CaptureError::Io)?;
        file.read_to_end(&mut data).map_err(CaptureError::Io)?;
        Ok((data, w, h, stride.max(w * bpp) as usize))
    }

    fn bgra_to_rgba_stride(src: &[u8], stride: usize, w: u32, h: u32, bpp: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(w as usize * h as usize * 4);
        for row in 0..h as usize {
            let end = (row * stride + w as usize * bpp).min(src.len());
            let start = row * stride;
            if start >= end {
                break;
            }
            out.extend(bgra_to_rgba(&src[start..end], bpp));
        }
        out
    }

    pub fn capture_full_screen(options: &CaptureOptions) -> CaptureResultT<CaptureResult> {
        let file =
            build_capture_file_path(options.output_dir.as_deref(), "ecran", OutputFormat::Png)?;
        let mut sess = connect()?;
        let idx = {
            let pos = pick_output(&sess.state.outputs, options.display_id, None)?;
            sess.state
                .outputs
                .iter()
                .position(|o| o.output == pos.output)
                .unwrap_or(0)
        };
        let info = sess.state.outputs[idx].clone();
        let (data, w, h, stride) = capture_output(&mut sess, &info)?;
        let rgba = bgra_to_rgba_stride(&data, stride, w, h, 4);
        finish(&file, w, h, &rgba, options)
    }

    pub fn capture_region(rect: Rect, options: &CaptureOptions) -> CaptureResultT<CaptureResult> {
        let file =
            build_capture_file_path(options.output_dir.as_deref(), "zone", OutputFormat::Png)?;
        let mut sess = connect()?;
        let (data, w, h, stride, ox, oy) = {
            let pos = pick_output(&sess.state.outputs, None, Some((rect.x, rect.y)))?;
            let idx = sess
                .state
                .outputs
                .iter()
                .position(|o| o.output == pos.output)
                .unwrap_or(0);
            let info = sess.state.outputs[idx].clone();
            let (data, w, h, stride) = capture_output(&mut sess, &info)?;
            (data, w, h, stride, info.x as i64, info.y as i64)
        };
        let rgba = bgra_to_rgba_stride(&data, stride, w, h, 4);
        let local = Rect {
            x: rect.x - ox,
            y: rect.y - oy,
            width: rect.width,
            height: rect.height,
        };
        match crop_rgba(&rgba, w as usize * 4, local, w, h) {
            Some((px, cw, ch)) => finish(&file, cw, ch, &px, options),
            None => Err(CaptureError::Parse(
                "région de capture hors de l'image".to_string(),
            )),
        }
    }

    pub fn list_displays() -> CaptureResultT<Vec<DisplayInfo>> {
        let sess = connect()?;
        Ok(sess
            .state
            .outputs
            .iter()
            .enumerate()
            .map(|(i, o)| DisplayInfo {
                id: (i + 1) as u32,
                name: o.name.clone(),
                width: o.width,
                height: o.height,
                is_main: i == 0,
            })
            .collect())
    }
}

pub struct LinuxCaptureProvider;

impl CaptureProvider for LinuxCaptureProvider {
    fn platform(&self) -> &'static str {
        "linux"
    }

    fn capture_full_screen(&self, options: &CaptureOptions) -> CaptureResultT<CaptureResult> {
        match detect_session() {
            Session::X11 => x11_impl::capture_full_screen(options),
            Session::Wayland => wayland_impl::capture_full_screen(options),
        }
    }

    fn capture_window(
        &self,
        window_id: u64,
        options: &CaptureOptions,
    ) -> CaptureResultT<CaptureResult> {
        match detect_session() {
            Session::X11 => x11_impl::capture_window(window_id, options),
            Session::Wayland => Err(CaptureError::Parse(
                "capture_window non disponible en Wayland natif (aucun protocole standard de fenêtre) : utiliser capture_region".to_string(),
            )),
        }
    }

    fn capture_region(
        &self,
        rect: Rect,
        options: &CaptureOptions,
    ) -> CaptureResultT<CaptureResult> {
        match detect_session() {
            Session::X11 => x11_impl::capture_region(rect, options),
            Session::Wayland => wayland_impl::capture_region(rect, options),
        }
    }

    fn capture_interactive(&self, options: &CaptureOptions) -> CaptureResultT<CaptureResult> {
        // Sélection manuelle via l'outil externe de la session (slop/slurp),
        // puis capture de la zone choisie : on réutilise capture_region, qui
        // gère le multi-écrans et le format de sortie demandé (PNG/JPEG).
        let session = detect_session();
        let rect = select_region_interactive(session)?;
        self.capture_region(rect, options)
    }

    fn list_displays(&self) -> CaptureResultT<Vec<DisplayInfo>> {
        match detect_session() {
            Session::X11 => x11_impl::list_displays(),
            Session::Wayland => wayland_impl::list_displays(),
        }
    }

    fn list_windows(&self) -> CaptureResultT<Vec<WindowInfo>> {
        match detect_session() {
            Session::X11 => x11_impl::list_windows(),
            Session::Wayland => Err(CaptureError::Parse(
                "list_windows non disponible en Wayland natif (aucun protocole standard de fenêtre) : lancer sous XWayland/X11".to_string(),
            )),
        }
    }

    fn open_in_file_manager(&self, path: &Path) -> CaptureResultT<()> {
        let output = std::process::Command::new("xdg-open")
            .arg(path)
            .output()
            .map_err(CaptureError::Io)?;
        if !output.status.success() {
            return Err(CaptureError::CommandFailed {
                command: "xdg-open".to_string(),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }
        Ok(())
    }

    fn copy_to_clipboard(&self, file_path: &str) -> CaptureResultT<()> {
        copy_to_clipboard_cmd(detect_session(), file_path)
    }

    fn capture_terminal_text(&self, options: &TerminalOptions) -> CaptureResultT<TerminalCapture> {
        // Le scrollback d'un terminal se lit dans le multiplexeur : sans tmux,
        // le buffer du tty d'un autre processus n'est pas accessible.
        let pane = std::env::var("TMUX_PANE").ok();
        if std::env::var_os("TMUX").is_none() && pane.is_none() {
            return Err(CaptureError::Parse(
                "capture_terminal sur Linux requiert tmux : lancer le serveur depuis un pane tmux (TMUX absent)".to_string(),
            ));
        }
        let args = args_for_tmux_capture_pane(options.max_lines, pane.as_deref());
        let stdout = run_command("tmux", &args)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_detection_prefers_xdg_session_type() {
        assert_eq!(session_from_env(Some("wayland"), false), Session::Wayland);
        assert_eq!(session_from_env(Some("x11"), true), Session::X11);
        assert_eq!(session_from_env(None, true), Session::Wayland);
        assert_eq!(session_from_env(None, false), Session::X11);
    }

    #[test]
    fn clipboard_program_depends_on_session() {
        assert_eq!(clipboard_program(Session::X11), "xclip");
        assert_eq!(clipboard_program(Session::Wayland), "wl-copy");
    }

    #[test]
    fn selector_program_depends_on_session() {
        assert_eq!(selector_program(Session::X11), ("slop", "%x %y %w %h"));
        assert_eq!(selector_program(Session::Wayland), ("slurp", "%x %y %w %h"));
    }

    #[test]
    fn selecteur_imprime_quatre_nombres_separes_par_des_espaces() {
        // Le format demandé doit rester parsable par parse_rect_output,
        // y compris avec des coordonnées négatives (écran secondaire).
        let (_, format) = selector_program(Session::X11);
        assert_eq!(format, "%x %y %w %h");
        let rect = crate::types::parse_rect_output("-1920 30 1920 1080\n").unwrap();
        assert_eq!(rect.x, -1920);
        assert_eq!(rect.width, 1920);
        assert_eq!(rect.height, 1080);
    }

    #[test]
    fn bgra_swizzle_met_alpha_opaque() {
        let src = [10u8, 20, 30, 0, 1, 2, 3, 255];
        let out = bgra_to_rgba(&src, 4);
        assert_eq!(out, vec![30, 20, 10, 255, 3, 2, 1, 255]);
    }

    #[test]
    fn crop_extrait_la_bonne_zone() {
        let w = 4u32;
        let h = 3u32;
        let mut src = Vec::new();
        for y in 0..h {
            for x in 0..w {
                src.extend_from_slice(&[x as u8, y as u8, 9, 255]);
            }
        }
        let rect = Rect {
            x: 1,
            y: 1,
            width: 2,
            height: 2,
        };
        let (out, cw, ch) = crop_rgba(&src, (w * 4) as usize, rect, w, h).unwrap();
        assert_eq!((cw, ch), (2, 2));
        assert_eq!(&out[0..4], &[1, 1, 9, 255]);
        assert_eq!(&out[8..12], &[1, 2, 9, 255]);
    }

    #[test]
    fn crop_hors_limites_renvoie_none() {
        let src = vec![0u8; 16 * 4];
        let rect = Rect {
            x: 10,
            y: 10,
            width: 2,
            height: 2,
        };
        assert!(crop_rgba(&src, 16, rect, 4, 1).is_none());
    }

    #[test]
    fn tmux_capture_pane_tout_le_scrollback() {
        assert_eq!(
            args_for_tmux_capture_pane(None, None),
            vec!["capture-pane", "-p", "-S", "-"]
        );
    }

    #[test]
    fn tmux_capture_pane_limite_et_pane() {
        assert_eq!(
            args_for_tmux_capture_pane(Some(50), Some("%3")),
            vec!["capture-pane", "-p", "-S", "-50", "-t", "%3"]
        );
    }
}
