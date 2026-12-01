//! System tray (Tauri core `tray-icon`, no plugin). Official S tray marks: white on a dark taskbar, black on a
//! light one. Menu: Open S · Hide main window · Settings · Quit S (localised from the stored language).
use crate::lifecycle;
use crate::state::{AppState, lock};
use crate::theme;
use s_core::prefs;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

const ID: &str = "s-tray";
const WHITE: &[u8] = include_bytes!("../icons/tray-white-32.png");
const BLACK: &[u8] = include_bytes!("../icons/tray-black-32.png");

fn icon() -> tauri::Result<Image<'static>> {
    Image::from_bytes(if theme::taskbar_is_light() {
        BLACK
    } else {
        WHITE
    })
}

fn labels(lang: &str) -> [&'static str; 4] {
    if lang == "en" {
        ["Open S", "Hide main window", "Settings", "Quit S"]
    } else {
        ["S'yi aç", "Ana pencereyi gizle", "Ayarlar", "S'den çık"]
    }
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let lang = prefs::lang(&lock(&app.state::<AppState>().prefs)).to_owned();
    let [open, hide, settings, quit] = labels(&lang);
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", open, true, None::<&str>)?,
            &MenuItem::with_id(app, "hide", hide, true, None::<&str>)?,
            &MenuItem::with_id(app, "settings", settings, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", quit, true, None::<&str>)?,
        ],
    )
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        .icon(icon()?)
        .tooltip("S")
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" => lifecycle::show_main(app, None),
            "hide" => lifecycle::hide_main(app),
            "settings" => lifecycle::show_main(app, Some("#/settings")),
            "quit" => lifecycle::request_quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                lifecycle::show_main(tray.app_handle(), None);
            }
        })
        .build(app)?;
    Ok(())
}

/// Re-localise the menu (language changed) and re-pick the icon (taskbar theme changed).
pub fn refresh(app: &AppHandle) {
    if let Some(t) = app.tray_by_id(ID) {
        if let Ok(m) = menu(app) {
            let _ = t.set_menu(Some(m));
        }
        if let Ok(i) = icon() {
            let _ = t.set_icon(Some(i));
        }
    }
}
