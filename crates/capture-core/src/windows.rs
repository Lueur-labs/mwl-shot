use crate::encode::finalize_capture;
use crate::output::build_capture_file_path;
use crate::provider::{CaptureError, CaptureProvider, CaptureResultT};
use crate::types::{
    parse_rect_output, CaptureOptions, CaptureResult, DisplayInfo, OutputFormat, Rect, WindowInfo,
};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;
use windows::core::{factory, Interface, Ref, BOOL, HSTRING};
use windows::Foundation::{IMemoryBuffer, MemoryBuffer, TypedEventHandler};
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem,
};
use windows::Graphics::DirectX::Direct3D11::{IDirect3DDevice, IDirect3DSurface};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::Imaging::{
    BitmapBufferAccessMode, BitmapEncoder, BitmapPixelFormat, SoftwareBitmap,
};
use windows::Storage::FileAccessMode;
use windows::Storage::Streams::{FileRandomAccessStream, IBuffer, IRandomAccessStream};
use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::WinRT::Direct3D11::CreateDirect3D11DeviceFromDXGIDevice;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::IMemoryBufferByteAccess;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowLongW, GetWindowModuleFileNameW, GetWindowRect, GetWindowTextW, IsWindow,
    GWL_EXSTYLE, MONITORINFOF_PRIMARY, WS_EX_TOOLWINDOW,
};

/// Script PowerShell qui charge le PNG et le place dans le presse-papiers
/// Windows (via System.Windows.Forms.Clipboard.SetImage).
fn clipboard_ps_script(file_path: &str) -> String {
    let escaped = file_path.replace('\'', "''");
    format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         Add-Type -AssemblyName System.Drawing; \
         [System.Windows.Forms.Clipboard]::SetImage([System.Drawing.Image]::FromFile('{escaped}'))"
    )
}

/// Script PowerShell de l'overlay de sélection interactive : une fenêtre sans
/// bordure couvre tout l'écran virtuel (assomblie), l'utilisateur tire un
/// rectangle à la souris, et le script imprime « x y largeur hauteur » en
/// coordonnées globales à la validation (clic relâché). Échap (ou un clic sans
/// déplacement) annule : le script imprime alors une ligne vide.
///
/// Les coordonnées globales correspondent à celles de `EnumDisplayMonitors`
/// (`rcMonitor`), donc directement consommables par `capture_region`.
fn selection_ps_script() -> String {
    r#"Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$vs = [System.Windows.Forms.SystemInformation]::VirtualScreen
$form = New-Object System.Windows.Forms.Form
$form.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::None
$form.StartPosition = [System.Windows.Forms.FormStartPosition]::Manual
$form.Location = New-Object System.Drawing.Point($vs.Left, $vs.Top)
$form.Size = New-Object System.Drawing.Size($vs.Width, $vs.Height)
$form.BackColor = [System.Drawing.Color]::Black
$form.Opacity = 0.35
$form.TopMost = $true
$form.Cursor = [System.Windows.Forms.Cursors]::Cross
$global:depart = $null
$global:rect = $null
$global:resultat = ''
$form.Add_MouseDown([System.Windows.Forms.MouseEventHandler]{ param($s, $e)
    if ($e.Button -eq [System.Windows.Forms.MouseButtons]::Left) {
        $global:depart = New-Object System.Drawing.Point($e.X, $e.Y)
    }
})
$form.Add_MouseMove([System.Windows.Forms.MouseEventHandler]{ param($s, $e)
    if ($null -ne $global:depart) {
        $x = [Math]::Min($global:depart.X, $e.X)
        $y = [Math]::Min($global:depart.Y, $e.Y)
        $w = [Math]::Abs($e.X - $global:depart.X)
        $h = [Math]::Abs($e.Y - $global:depart.Y)
        $global:rect = New-Object System.Drawing.Rectangle($x, $y, $w, $h)
        $s.Invalidate()
    }
})
$form.Add_MouseUp([System.Windows.Forms.MouseEventHandler]{ param($s, $e)
    if ($null -ne $global:depart -and $e.Button -eq [System.Windows.Forms.MouseButtons]::Left) {
        $x = [Math]::Min($global:depart.X, $e.X) + $s.Location.X
        $y = [Math]::Min($global:depart.Y, $e.Y) + $s.Location.Y
        $w = [Math]::Abs($e.X - $global:depart.X)
        $h = [Math]::Abs($e.Y - $global:depart.Y)
        if ($w -ge 1 -and $h -ge 1) { $global:resultat = "$x $y $w $h" }
        $s.Close()
    }
})
$form.Add_Paint([System.Windows.Forms.PaintEventHandler]{ param($s, $e)
    if ($null -ne $global:rect) {
        $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::Lime, 2)
        $e.Graphics.DrawRectangle($pen, $global:rect)
        $pen.Dispose()
    }
})
$form.Add_KeyDown([System.Windows.Forms.KeyEventHandler]{ param($s, $e)
    if ($e.KeyCode -eq [System.Windows.Forms.Keys]::Escape) {
        $global:resultat = ''
        $s.Close()
    }
})
$form.ShowDialog() | Out-Null
Write-Output $global:resultat
"#
    .to_string()
}

/// Lance l'overlay de sélection Windows et renvoie la zone choisie en
/// coordonnées globales, ou `None` si l'utilisateur a annulé.
fn run_selection_overlay() -> CaptureResultT<Option<Rect>> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-Command",
            &selection_ps_script(),
        ])
        .output()
        .map_err(CaptureError::Io)?;
    if !output.status.success() {
        return Err(CaptureError::CommandFailed {
            command: "powershell".to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(parse_rect_output(&String::from_utf8_lossy(&output.stdout)))
}

const FRAME_TIMEOUT: Duration = Duration::from_secs(10);

fn werr(e: windows::core::Error) -> CaptureError {
    CaptureError::Parse(e.to_string())
}

fn com_init() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn com_uninit() {
    unsafe { CoUninitialize() };
}

fn block_on<T>(op: &windows_future::IAsyncOperation<T>) -> windows::core::Result<T>
where
    T: windows::core::RuntimeType + 'static,
{
    loop {
        match op.Status()? {
            windows_future::AsyncStatus::Started => std::thread::sleep(Duration::from_millis(20)),
            _ => return op.GetResults(),
        }
    }
}

fn block_on_action(op: &windows_future::IAsyncAction) -> windows::core::Result<()> {
    loop {
        match op.Status()? {
            windows_future::AsyncStatus::Started => std::thread::sleep(Duration::from_millis(20)),
            _ => return op.GetResults(),
        }
    }
}

fn d3d_device() -> windows::core::Result<IDirect3DDevice> {
    unsafe {
        let mut device: Option<ID3D11Device> = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE(std::ptr::null_mut()),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?;
        let dxgi: IDXGIDevice = device.expect("device créé").cast()?;
        CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()
    }
}

struct Monitor {
    hmon: HMONITOR,
    rect: RECT,
    is_main: bool,
    name: String,
}

fn enum_monitors() -> CaptureResultT<Vec<Monitor>> {
    unsafe {
        let mut handles: Vec<HMONITOR> = Vec::new();
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitors_proc),
            LPARAM(&mut handles as *mut _ as isize),
        );
        let mut out = Vec::new();
        for h in handles {
            let mut info: MONITORINFOEXW = std::mem::zeroed();
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(h, std::ptr::addr_of_mut!(info.monitorInfo)).as_bool() {
                let device = info.szDevice;
                let end = device.iter().position(|&c| c == 0).unwrap_or(device.len());
                out.push(Monitor {
                    hmon: h,
                    rect: info.monitorInfo.rcMonitor,
                    is_main: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                    name: String::from_utf16_lossy(&device[..end]),
                });
            }
        }
        Ok(out)
    }
}

unsafe extern "system" fn enum_monitors_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<HMONITOR>);
    out.push(hmon);
    BOOL(1)
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<HWND>);
    let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if IsWindow(Some(hwnd)).as_bool() && style & WS_EX_TOOLWINDOW.0 == 0 {
        let mut buf = [0u16; 256];
        if GetWindowTextW(hwnd, &mut buf) > 0 {
            out.push(hwnd);
        }
    }
    BOOL(1)
}

fn capture_one_frame(
    item: &GraphicsCaptureItem,
    device: &IDirect3DDevice,
) -> CaptureResultT<SoftwareBitmap> {
    let size = item.Size().map_err(werr)?;
    let pool = Direct3D11CaptureFramePool::Create(
        device,
        DirectXPixelFormat::B8G8R8A8UIntNormalized,
        2,
        size,
    )
    .map_err(werr)?;
    let (tx, rx) = mpsc::channel::<Direct3D11CaptureFrame>();
    let handler = TypedEventHandler::<Direct3D11CaptureFramePool, windows::core::IInspectable>::new(
        move |pool: Ref<Direct3D11CaptureFramePool>, _args: Ref<windows::core::IInspectable>| {
            if let Ok(p) = pool.ok() {
                if let Ok(frame) = p.TryGetNextFrame() {
                    let _ = tx.send(frame);
                }
            }
            Ok(())
        },
    );
    pool.FrameArrived(&handler).map_err(werr)?;
    let session = pool.CreateCaptureSession(item).map_err(werr)?;
    session.StartCapture().map_err(werr)?;
    let frame = rx
        .recv_timeout(FRAME_TIMEOUT)
        .map_err(|_| CaptureError::CommandFailed {
            command: "WGC FrameArrived".to_string(),
            stderr: format!("aucune image reçue en {:?}", FRAME_TIMEOUT),
        })?;
    let _ = session.Close();
    let _ = pool.Close();
    let surface: IDirect3DSurface = frame.Surface().map_err(werr)?;
    let bitmap = block_on(&SoftwareBitmap::CreateCopyFromSurfaceAsync(&surface).map_err(werr)?)
        .map_err(werr)?;
    frame.Close().map_err(werr)?;
    Ok(bitmap)
}

fn bitmap_pixels(bitmap: &SoftwareBitmap) -> CaptureResultT<(Vec<u8>, u32, u32, i32)> {
    let buffer = bitmap
        .LockBuffer(BitmapBufferAccessMode::Read)
        .map_err(werr)?;
    let byte_access: IMemoryBufferByteAccess = buffer.cast().map_err(werr)?;
    let plane = buffer.GetPlaneDescription(0).map_err(werr)?;
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut capacity = 0u32;
    unsafe {
        byte_access
            .GetBuffer(&mut ptr, &mut capacity)
            .map_err(werr)?;
        let start = plane.StartIndex as usize;
        let len = (plane.Stride * plane.Height) as usize;
        let src = std::slice::from_raw_parts(ptr.add(start), len);
        Ok((
            src.to_vec(),
            bitmap.PixelWidth().map_err(werr)? as u32,
            bitmap.PixelHeight().map_err(werr)? as u32,
            plane.Stride,
        ))
    }
}

fn crop_bgra(
    src: &[u8],
    stride: i32,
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
    let w = x1 - x0;
    let h = y1 - y0;
    let mut out = vec![0u8; (w * h * 4) as usize];
    for row in 0..h as usize {
        let src_off = (y0 as usize + row) * stride as usize + x0 as usize * 4;
        let dst_off = row * w as usize * 4;
        out[dst_off..dst_off + w as usize * 4]
            .copy_from_slice(&src[src_off..src_off + w as usize * 4]);
    }
    Some((out, w, h))
}

fn bitmap_from_cropped(pixels: &[u8], w: u32, h: u32) -> CaptureResultT<SoftwareBitmap> {
    let mem = MemoryBuffer::Create(pixels.len() as u32).map_err(werr)?;
    let mem_buf: IMemoryBuffer = mem.cast().map_err(werr)?;
    unsafe {
        let ba: IMemoryBufferByteAccess = mem_buf.cast().map_err(werr)?;
        let mut ptr: *mut u8 = std::ptr::null_mut();
        let mut capacity = 0u32;
        ba.GetBuffer(&mut ptr, &mut capacity).map_err(werr)?;
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), ptr, pixels.len());
    }
    let buf: IBuffer = mem_buf.cast().map_err(werr)?;
    SoftwareBitmap::CreateCopyFromBuffer(&buf, BitmapPixelFormat::Bgra8, w as i32, h as i32)
        .map_err(werr)
}

fn save_png(bitmap: &SoftwareBitmap, file: &std::path::Path) -> CaptureResultT<()> {
    let stream: IRandomAccessStream = block_on(
        &FileRandomAccessStream::OpenAsync(
            &HSTRING::from(file.to_string_lossy().as_ref()),
            FileAccessMode::ReadWrite,
        )
        .map_err(werr)?,
    )
    .map_err(werr)?;
    let encoder = block_on(
        &BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId().map_err(werr)?, &stream)
            .map_err(werr)?,
    )
    .map_err(werr)?;
    encoder.SetSoftwareBitmap(bitmap).map_err(werr)?;
    block_on_action(&encoder.FlushAsync().map_err(werr)?).map_err(werr)?;
    Ok(())
}

pub struct WindowsCaptureProvider;

impl WindowsCaptureProvider {
    fn capture_item(
        &self,
        item: &GraphicsCaptureItem,
        crop: Option<Rect>,
        file: &std::path::Path,
        options: &CaptureOptions,
    ) -> CaptureResultT<CaptureResult> {
        com_init();
        let result = (|| {
            let device = d3d_device().map_err(werr)?;
            let bitmap = capture_one_frame(item, &device)?;
            let final_bitmap = match crop {
                Some(rect) => {
                    let (src, w, h, stride) = bitmap_pixels(&bitmap)?;
                    let (pixels, cw, ch) =
                        crop_bgra(&src, stride, rect, w, h).ok_or_else(|| {
                            CaptureError::Parse("région de capture hors de l'image".to_string())
                        })?;
                    bitmap_from_cropped(&pixels, cw, ch)?
                }
                None => bitmap,
            };
            // Le PNG (sans perte) est toujours écrit d'abord ; le JPEG demandé en
            // option est produit par transcodage (voir `encode::finalize_capture`).
            save_png(&final_bitmap, file)?;
            finalize_capture(file.to_path_buf(), options.format, options.quality)
        })();
        com_uninit();
        result
    }

    fn item_for_monitor(hmon: HMONITOR) -> CaptureResultT<GraphicsCaptureItem> {
        let interop: IGraphicsCaptureItemInterop =
            factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(werr)?;
        unsafe { interop.CreateForMonitor::<GraphicsCaptureItem>(hmon) }.map_err(werr)
    }

    fn item_for_window(hwnd: HWND) -> CaptureResultT<GraphicsCaptureItem> {
        let interop: IGraphicsCaptureItemInterop =
            factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(werr)?;
        unsafe { interop.CreateForWindow::<GraphicsCaptureItem>(hwnd) }.map_err(werr)
    }
}

impl CaptureProvider for WindowsCaptureProvider {
    fn platform(&self) -> &'static str {
        "windows"
    }

    fn capture_full_screen(&self, options: &CaptureOptions) -> CaptureResultT<CaptureResult> {
        let file =
            build_capture_file_path(options.output_dir.as_deref(), "ecran", OutputFormat::Png)?;
        let monitors = enum_monitors()?;
        let target = match options.display_id {
            Some(id) => monitors
                .get((id.saturating_sub(1)) as usize)
                .ok_or_else(|| CaptureError::Parse(format!("écran {id} inconnu")))?,
            None => monitors
                .iter()
                .find(|m| m.is_main)
                .or(monitors.first())
                .ok_or_else(|| CaptureError::Parse("aucun écran détecté".to_string()))?,
        };
        let item = Self::item_for_monitor(target.hmon)?;
        self.capture_item(&item, None, &file, options)
    }

    fn capture_window(
        &self,
        window_id: u64,
        options: &CaptureOptions,
    ) -> CaptureResultT<CaptureResult> {
        let file =
            build_capture_file_path(options.output_dir.as_deref(), "fenetre", OutputFormat::Png)?;
        let hwnd = HWND(window_id as usize as *mut std::ffi::c_void);
        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                return Err(CaptureError::Parse(format!(
                    "fenêtre {window_id} inexistante"
                )));
            }
        }
        let item = Self::item_for_window(hwnd)?;
        self.capture_item(&item, None, &file, options)
    }

    fn capture_region(
        &self,
        rect: Rect,
        options: &CaptureOptions,
    ) -> CaptureResultT<CaptureResult> {
        let file =
            build_capture_file_path(options.output_dir.as_deref(), "zone", OutputFormat::Png)?;
        let monitors = enum_monitors()?;
        let mon = monitors
            .iter()
            .find(|m| {
                rect.x >= m.rect.left as i64
                    && rect.x < m.rect.right as i64
                    && rect.y >= m.rect.top as i64
                    && rect.y < m.rect.bottom as i64
            })
            .ok_or_else(|| {
                CaptureError::Parse("origine de la région hors de tout écran".to_string())
            })?;
        let crop = Rect {
            x: rect.x - mon.rect.left as i64,
            y: rect.y - mon.rect.top as i64,
            width: rect.width,
            height: rect.height,
        };
        let item = Self::item_for_monitor(mon.hmon)?;
        self.capture_item(&item, Some(crop), &file, options)
    }

    fn capture_interactive(&self, options: &CaptureOptions) -> CaptureResultT<CaptureResult> {
        // WGC n'a pas de sélecteur natif : un overlay WinForms (PowerShell)
        // recueille la zone choisie, puis capture_region (WGC) la capture —
        // le multi-écrans et le format de sortie demandé sont réutilisés.
        match run_selection_overlay()? {
            Some(rect) => self.capture_region(rect, options),
            None => Err(CaptureError::Parse(
                "capture interactive annulée par l'utilisateur (aucune zone choisie)".to_string(),
            )),
        }
    }

    fn list_displays(&self) -> CaptureResultT<Vec<DisplayInfo>> {
        let monitors = enum_monitors()?;
        Ok(monitors
            .iter()
            .enumerate()
            .map(|(i, m)| DisplayInfo {
                id: (i + 1) as u32,
                name: m.name.clone(),
                width: (m.rect.right - m.rect.left) as u32,
                height: (m.rect.bottom - m.rect.top) as u32,
                is_main: m.is_main,
            })
            .collect())
    }

    fn list_windows(&self) -> CaptureResultT<Vec<WindowInfo>> {
        unsafe {
            let mut handles: Vec<HWND> = Vec::new();
            EnumWindows(
                Some(enum_windows_proc),
                LPARAM(&mut handles as *mut _ as isize),
            )
            .map_err(werr)?;
            let mut out = Vec::new();
            for hwnd in handles {
                let mut title_buf = [0u16; 512];
                let title_len = GetWindowTextW(hwnd, &mut title_buf);
                let title = String::from_utf16_lossy(&title_buf[..title_len.max(0) as usize]);
                let mut module_buf = [0u16; 1024];
                let module_len = GetWindowModuleFileNameW(hwnd, &mut module_buf);
                let app = if module_len > 0 {
                    let path = String::from_utf16_lossy(&module_buf[..module_len as usize]);
                    std::path::Path::new(&path)
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                let mut rect = RECT::default();
                GetWindowRect(hwnd, &mut rect).map_err(werr)?;
                out.push(WindowInfo {
                    id: hwnd.0 as u64,
                    title,
                    app,
                    bounds: Rect {
                        x: rect.left as i64,
                        y: rect.top as i64,
                        width: (rect.right - rect.left) as u32,
                        height: (rect.bottom - rect.top) as u32,
                    },
                });
            }
            Ok(out)
        }
    }

    fn open_in_file_manager(&self, path: &std::path::Path) -> CaptureResultT<()> {
        // explorer.exe renvoie un code de sortie non nul même en cas de succès :
        // on se contente de le lancer sans attendre son exit code.
        std::process::Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(CaptureError::Io)?;
        Ok(())
    }

    fn copy_to_clipboard(&self, file_path: &str) -> CaptureResultT<()> {
        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &clipboard_ps_script(file_path),
            ])
            .output()
            .map_err(CaptureError::Io)?;
        if !output.status.success() {
            return Err(CaptureError::CommandFailed {
                command: "powershell".to_string(),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_extrait_la_bonne_zone() {
        let w = 4u32;
        let h = 3u32;
        let stride = (w * 4) as i32;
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
        let (out, cw, ch) = crop_bgra(&src, stride, rect, w, h).unwrap();
        assert_eq!((cw, ch), (2, 2));
        assert_eq!(&out[0..4], &[1, 1, 9, 255]);
        assert_eq!(&out[4..8], &[2, 1, 9, 255]);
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
        assert!(crop_bgra(&src, 16, rect, 4, 1).is_none());
    }

    #[test]
    fn clipboard_ps_script_escapes_single_quotes() {
        let script = clipboard_ps_script("C:\\Users\\a'b\\capture.png");
        assert!(
            script.contains("FromFile('C:\\Users\\a''b\\capture.png')"),
            "script: {script}"
        );
        assert!(script.contains("Clipboard]::SetImage"), "script: {script}");
    }

    #[test]
    fn selection_script_couvre_ecran_virtuel_et_imprime_la_zone() {
        let script = selection_ps_script();
        assert!(script.contains("VirtualScreen"), "script: {script}");
        assert!(script.contains("Add_MouseUp"), "script: {script}");
        assert!(script.contains("Escape"), "script: {script}");
        assert!(
            script.contains("Write-Output $global:resultat"),
            "script: {script}"
        );
    }

    #[test]
    fn selection_output_se_parse_en_rect() {
        // L'overlay imprime « x y largeur hauteur » ; une ligne vide = annulation.
        assert_eq!(
            parse_rect_output("10 20 300 200\n"),
            Some(Rect {
                x: 10,
                y: 20,
                width: 300,
                height: 200
            })
        );
        assert_eq!(parse_rect_output("\n"), None);
    }

    #[test]
    fn crop_est_serree_aux_bords() {
        let w = 4u32;
        let h = 2u32;
        let stride = (w * 4) as i32;
        let src = vec![7u8; (stride * h as i32) as usize];
        let rect = Rect {
            x: -5,
            y: 0,
            width: 100,
            height: 2,
        };
        let (out, cw, ch) = crop_bgra(&src, stride, rect, w, h).unwrap();
        assert_eq!((cw, ch), (4, 2));
        assert_eq!(out.len(), (4 * 2 * 4) as usize);
    }
}
