//! Browser shortcuts. Read only from the engine's AcceleratorKeyPressed event of S Browser's own views — there is no
//! keyboard hook and nothing is recorded. Ctrl+Alt (AltGr on a Turkish keyboard: @, €, {, [ …) is never a shortcut.
//! Keys the engine already handles in web tabs (Ctrl+F, Ctrl+R/F5, Alt+←/→, Ctrl+P, zoom, F12) stay with the engine.
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};

pub const CTRL: u32 = 1 << 16;
pub const SHIFT: u32 = 1 << 17;
pub const ALT: u32 = 1 << 18;

fn down(vk: u16) -> bool {
    unsafe { GetKeyState(vk as i32) < 0 }
}

/// Encoded `vk | modifiers` for the shortcuts S Browser handles, else `None` (the key goes on to the page).
pub fn encode(vk: u32, ctrl: bool, shift: bool, alt: bool, chrome_view: bool) -> Option<u32> {
    if ctrl && alt {
        return None;
    }
    let m = (if ctrl { CTRL } else { 0 })
        | (if shift { SHIFT } else { 0 })
        | (if alt { ALT } else { 0 });
    let k = vk | m;
    const T: u32 = 0x54;
    const W: u32 = 0x57;
    const L: u32 = 0x4C;
    const D: u32 = 0x44;
    const H: u32 = 0x48;
    const J: u32 = 0x4A;
    const N: u32 = 0x4E;
    const A: u32 = 0x41;
    const R: u32 = 0x52;
    const TAB: u32 = 0x09;
    const F5: u32 = 0x74;
    const F11: u32 = 0x7A;
    const ESC: u32 = 0x1B;
    const DEL: u32 = 0x2E;
    const LEFT: u32 = 0x25;
    const RIGHT: u32 = 0x27;
    const HOME: u32 = 0x24;
    let ours = [
        T | CTRL,
        W | CTRL,
        T | CTRL | SHIFT,
        L | CTRL,
        TAB | CTRL,
        TAB | CTRL | SHIFT,
        D | CTRL,
        H | CTRL,
        J | CTRL,
        N | CTRL | SHIFT,
        A | CTRL | SHIFT,
        DEL | CTRL | SHIFT,
        ESC | SHIFT,
        F11,
        HOME | ALT,
    ];
    // in the browser interface the engine's own accelerators are off, so reload and history keys come here too
    let chrome_only = [R | CTRL, F5, LEFT | ALT, RIGHT | ALT];
    let digit = ctrl && !shift && (0x31..=0x39).contains(&vk);
    (ours.contains(&k) || digit || (chrome_view && chrome_only.contains(&k))).then_some(k)
}

pub fn browser_key(a: &ICoreWebView2AcceleratorKeyPressedEventArgs) -> Option<u32> {
    browser_key_in(a, false)
}

pub fn browser_key_in(
    a: &ICoreWebView2AcceleratorKeyPressedEventArgs,
    chrome_view: bool,
) -> Option<u32> {
    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND(0);
    let mut vk = 0u32;
    let mut st = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
    unsafe {
        a.KeyEventKind(&mut kind).ok()?;
        a.VirtualKey(&mut vk).ok()?;
        let _ = a.PhysicalKeyStatus(&mut st);
    }
    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
        && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
    {
        return None;
    }
    // held keys do not repeat browser actions (one Ctrl+W closes one tab)
    if st.WasKeyDown.as_bool() {
        return None;
    }
    encode(
        vk,
        down(VK_CONTROL.0),
        down(VK_SHIFT.0),
        down(VK_MENU.0),
        chrome_view,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn altgr_and_page_keys_are_not_taken() {
        assert_eq!(encode(0x54, true, false, false, false), Some(0x54 | CTRL));
        // AltGr+Q (@ on a Turkish keyboard) arrives as Ctrl+Alt+Q
        assert_eq!(encode(0x51, true, false, true, false), None);
        assert_eq!(encode(0x54, true, false, true, false), None);
        // Ctrl+F, Ctrl+R stay with the engine in web tabs
        assert_eq!(encode(0x46, true, false, false, false), None);
        assert_eq!(encode(0x52, true, false, false, false), None);
        assert_eq!(encode(0x52, true, false, false, true), Some(0x52 | CTRL));
        assert_eq!(encode(0x33, true, false, false, false), Some(0x33 | CTRL));
        assert_eq!(
            encode(0x41, false, false, false, false),
            None,
            "plain typing"
        );
    }
}
