//! Harmless QA test window (Phase 05 native QA only; never shipped). Opens one plain window without taking focus,
//! closes itself after 3 minutes. If its file name contains "min", it enforces a 900×700 px minimum size so the
//! "minimum size" result can be tested; if it contains "late", the window appears only after 8 s (cancel test).
#[cfg(windows)]
fn main() {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;

    static mut MIN: bool = false;
    unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe {
            match m {
                WM_GETMINMAXINFO if MIN => {
                    let mm = &mut *(lp.0 as *mut MINMAXINFO);
                    mm.ptMinTrackSize.x = 900;
                    mm.ptMinTrackSize.y = 700;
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
        let inst = GetModuleHandleW(None).unwrap();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst.into(),
            lpszClassName: w!("SQaTestWindow"),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("SQaTestWindow"),
            w!("S QA test window"),
            WS_OVERLAPPEDWINDOW,
            200,
            200,
            600,
            400,
            None,
            None,
            Some(inst.into()),
            None,
        )
        .unwrap();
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
