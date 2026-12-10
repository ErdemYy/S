//! Browser settings. Every field has a real effect in the host; nothing here is decorative. Stored as one JSON
//! document in the browser store; unknown fields are refused.
use crate::addr::Engine;
use crate::memory::{Mode, Saver};
use crate::session::TabLayout;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Startup {
    /// restore the previous tabs (lazily)
    Restore,
    /// a new tab page only
    NewTab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Lang {
    Tr,
    En,
}

/// WebView2 tracking prevention levels (`COREWEBVIEW2_TRACKING_PREVENTION_LEVEL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tracking {
    None,
    Basic,
    Balanced,
    Strict,
}
impl Tracking {
    pub fn engine(self) -> i32 {
        match self {
            Tracking::None => 0,
            Tracking::Basic => 1,
            Tracking::Balanced => 2,
            Tracking::Strict => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewTabPage {
    pub favorites: bool,
    pub recent: bool,
    pub spaces: bool,
    pub continue_browsing: bool,
    pub notes: bool,
    pub assistant: bool,
    pub memory: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub lang: Lang,
    pub theme: Theme,
    pub reduced_motion: bool,
    pub layout: TabLayout,
    pub startup: Startup,
    pub engine: Engine,
    pub saver: Saver,
    pub history: bool,
    pub history_days: u32,
    pub tracking: Tracking,
    /// WebView2 "SmartScreen" reputation checking (on by default; the user may turn it off)
    pub smart_screen: bool,
    pub ask_download_folder: bool,
    /// empty = the user's Downloads folder
    pub download_dir: String,
    pub devtools: bool,
    /// S integration (named pipe to S, only while S runs)
    pub s_link: bool,
    /// tell S's Island when a download finishes (no file name, no address)
    pub island_downloads: bool,
    pub ntp: NewTabPage,
    /// the AI side panel may be opened (it loads nothing until it is)
    pub ai_panel: bool,
    /// hardware acceleration stays on; turning it off needs a restart (measured effect: BROWSER_PERFORMANCE_BUDGET §6)
    pub gpu: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            lang: Lang::Tr,
            theme: Theme::System,
            reduced_motion: false,
            layout: TabLayout::Horizontal,
            startup: Startup::Restore,
            engine: Engine::DuckDuckGo,
            saver: Saver::preset(Mode::Balanced),
            history: true,
            history_days: 90,
            tracking: Tracking::Balanced,
            smart_screen: true,
            ask_download_folder: false,
            download_dir: String::new(),
            devtools: true,
            s_link: true,
            island_downloads: false,
            ntp: NewTabPage {
                favorites: true,
                recent: false,
                spaces: true,
                continue_browsing: true,
                notes: false,
                assistant: false,
                memory: true,
            },
            ai_panel: true,
            gpu: true,
        }
    }
}

impl Settings {
    pub fn sanitized(mut self) -> Settings {
        self.saver = self.saver.sanitized();
        self.history_days = self.history_days.clamp(1, 3650);
        if self.download_dir.len() > 1024
            || self.download_dir.contains('\0')
            || (!self.download_dir.is_empty()
                && !std::path::Path::new(&self.download_dir).is_absolute())
        {
            self.download_dir.clear();
        }
        self
    }
}
