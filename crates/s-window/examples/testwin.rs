//! Harmless QA test window (Phase 05 native QA only; never shipped). Opens one plain window without taking focus,
//! closes itself after 3 minutes. If its file name contains "min", it enforces a 900×700 px minimum size so the
//! "minimum size" result can be tested; argument `text` (Phase 23) paints sample lines for real capture and OCR, stays on
//! top and is wider; argument `protected` additionally refuses capture; if it contains "late", the window appears only after 8 s (cancel test).
#[cfg(windows)]
fn main() {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;

    static mut MIN: bool = false;
    static mut TEXT: bool = false;
    const LINES: [&str; 5] = [
        "Çalışma ağacı güncellendi: İstanbul, Iğdır",
        "Şifre değişikliği için öğretici bölüm",
        "The quick brown fox jumps over the lazy dog",
        "error[E0308]: mismatched types in main.rs",
        "Build finished with 3 warnings",
    ];
    unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe {
            match m {
                WM_GETMINMAXINFO if MIN => {
                    let mm = &mut *(lp.0 as *mut MINMAXINFO);
                    mm.ptMinTrackSize.x = 900;
                    mm.ptMinTrackSize.y = 700;
                    LRESULT(0)
                }
                WM_PAINT if TEXT => {
                    use windows::Win32::Graphics::Gdi::*;
                    let mut ps = PAINTSTRUCT::default();
                    let dc = BeginPaint(h, &mut ps);
                    let mut r = Default::default();
                    let _ = GetClientRect(h, &mut r);
                    FillRect(dc, &r, HBRUSH(GetStockObject(WHITE_BRUSH).0));
                    let font = CreateFontW(
                        30,
                        0,
                        0,
                        0,
                        400,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET,
                        OUT_DEFAULT_PRECIS,
                        CLIP_DEFAULT_PRECIS,
                        CLEARTYPE_QUALITY,
                        0,
                        w!("Segoe UI"),
                    );
                    let old = SelectObject(dc, font.into());
                    for (i, l) in LINES.iter().enumerate() {
                        let t: Vec<u16> = l.encode_utf16().collect();
                        let _ = TextOutW(dc, 24, 20 + 48 * i as i32, &t);
                    }
                    SelectObject(dc, old);
                    let _ = DeleteObject(font.into());
                    let _ = EndPaint(h, &ps);
                    LRESULT(0)
                }
                WM_TIMER | WM_CLOSE => {
                    let _ = DestroyWindow(h);
                    LRESULT(0)
                }
                WM_DESTROY => {
                    PostQuitMessage(0);
                    LRESULT(0)
                }
                _ => DefWindowProcW(h, m, wp, lp),
            }
        }
    }
    let me = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|f| f.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    if me.contains("late") {
        std::thread::sleep(std::time::Duration::from_secs(8));
    }
    unsafe {
        MIN = me.contains("min");
        let mode = std::env::args().nth(1).unwrap_or_default();
        TEXT = mode == "text" || mode == "protected";
        let inst = GetModuleHandleW(None).unwrap();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst.into(),
            lpszClassName: w!("SQaTestWindow"),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            if TEXT {
                WS_EX_TOPMOST
            } else {
                WINDOW_EX_STYLE(0)
            },
            w!("SQaTestWindow"),
            w!("S QA test window"),
            WS_OVERLAPPEDWINDOW,
            200,
            200,
            if TEXT { 760 } else { 600 },
            if TEXT { 340 } else { 400 },
            None,
            None,
            Some(inst.into()),
            None,
        )
        .unwrap();
        if mode == "protected" {
            let _ = SetWindowDisplayAffinity(h, WDA_MONITOR);
        }
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        SetTimer(Some(h), 1, 180_000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(not(windows))]
fn main() {}
