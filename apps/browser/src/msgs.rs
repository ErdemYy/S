//! Messages from the trusted browser interface (the chrome view). Only the chrome view's WebMessageReceived reaches
//! this parser, and only when the message source is the chrome origin; web tabs have web messaging disabled.
//! Unknown messages or fields are refused.
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rc {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NavAct {
    Back,
    Forward,
    Reload,
    HardReload,
    Stop,
    Home,
}

#[derive(Debug, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "t",
    deny_unknown_fields
)]
pub enum Msg {
    Ready {},
    /// content rectangles in CSS pixels (1 = single, 2 = split) and the device pixel ratio
    Layout {
        panes: Vec<Rc>,
        dpr: f64,
        /// a menu, dialog or panel covers the content area: hide web views meanwhile
        overlay: bool,
        /// the browser interface is hidden (page or window full screen)
        bare: bool,
    },
    Go {
        input: String,
        #[serde(default)]
        new_tab: bool,
    },
    Nav {
        act: NavAct,
    },
    NewTab {
        url: Option<String>,
    },
    Close {
        id: u32,
    },
    Activate {
        id: u32,
    },
    Reopen {},
    Duplicate {
        id: u32,
    },
    Move {
        id: u32,
        to: usize,
    },
    Pin {
        id: u32,
        on: bool,
    },
    Mute {
        id: u32,
        on: bool,
    },
    Sleep {
        id: u32,
    },
    Wake {
        id: u32,
    },
    Discard {
        id: u32,
    },
    KeepAwake {
        id: u32,
        on: bool,
    },
    CloseOthers {
        id: u32,
    },
    CloseRight {
        id: u32,
    },
    GroupNew {
        ids: Vec<u32>,
        name: String,
        color: String,
    },
    GroupEdit {
        id: u32,
        name: String,
        color: String,
    },
    GroupCollapse {
        id: u32,
        on: bool,
    },
    Ungroup {
        id: u32,
    },
    SetGroup {
        id: u32,
        group: Option<u32>,
    },
    SetSpace {
        id: u32,
        space: Option<i64>,
    },
    /// show two tabs side by side
    Split {
        a: u32,
        b: u32,
    },
    Unsplit {},
    Swap {},
    FocusPane {
        i: usize,
    },
    Settings {
        value: Value,
    },
    PromptReply {
        id: u32,
        allow: bool,
        remember: bool,
    },
    Window {
        private: bool,
        profile: Option<String>,
    },
    Fullscreen {},
    DevTools {},
    /// the task manager panel is open: sample processes every second; closed: stop sampling
    Tasks {
        open: bool,
    },
    Space {
        id: Option<i64>,
    },
    Recovery {
        restore: bool,
        skip_last: bool,
    },
    Req {
        id: u32,
        q: Value,
    },
}

/// Data requests answered with `{t:"reply", id, ok, data | err}`.
#[derive(Debug, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "k",
    deny_unknown_fields
)]
pub enum Query {
    Suggest {
        text: String,
    },
    History {
        q: String,
        from: Option<i64>,
        to: Option<i64>,
        offset: u32,
    },
    HistoryDelete {
        id: i64,
    },
    HistoryClear {
        from: i64,
        to: i64,
    },
    Bookmarks {
        parent: Option<i64>,
    },
    BookmarkSearch {
        q: String,
    },
    BookmarkAll {},
    BookmarkAdd {
        parent: Option<i64>,
        title: String,
        url: String,
        space: Option<i64>,
    },
    BookmarkFolder {
        parent: Option<i64>,
        title: String,
    },
    BookmarkEdit {
        id: i64,
        title: String,
        url: Option<String>,
    },
    BookmarkDelete {
        id: i64,
    },
    BookmarkMove {
        id: i64,
        parent: Option<i64>,
        pos: i64,
    },
    BookmarkBar {
        id: i64,
        on: bool,
    },
    BookmarkSpace {
        id: i64,
        space: Option<i64>,
    },
    BookmarkToggle {
        url: String,
        title: String,
    },
    BookmarkImport {},
    BookmarkExport {},
    Tiles {},
    TileAdd {
        title: String,
        url: String,
    },
    TileEdit {
        id: i64,
        title: String,
        url: String,
    },
    TileDelete {
        id: i64,
    },
    TileOrder {
        ids: Vec<i64>,
    },
    Note {},
    NoteSet {
        text: String,
    },
    Downloads {},
    DownloadAct {
        id: i64,
        act: String,
    },
    DownloadRemove {
        id: Option<i64>,
    },
    DownloadFolder {},
    Perms {},
    PermSet {
        origin: String,
        kind: String,
        decision: Option<String>,
    },
    PermClear {
        origin: Option<String>,
    },
    ClearData {
        kinds: Vec<String>,
        since_ms: Option<i64>,
    },
    Spaces {},
    SpaceAdd {
        name: String,
        color: String,
        icon: String,
    },
    SpaceEdit {
        id: i64,
        name: String,
        color: String,
        icon: String,
    },
    SpaceDelete {
        id: i64,
    },
    SpaceProject {
        id: i64,
        project_id: Option<String>,
        project_name: Option<String>,
    },
    SpaceProfile {
        id: i64,
        profile: Option<String>,
    },
    SpaceLinks {
        id: i64,
    },
    LinkAdd {
        space: i64,
        title: String,
        url: String,
    },
    LinkDelete {
        id: i64,
    },
    Profiles {},
    ProfileAdd {
        label: String,
        color: String,
    },
    ProfileDelete {
        name: String,
    },
    Tasks {},
    SStatus {},
    SProjects {},
    SDevLinks {},
    /// selected text or visible page text of the active tab (minimal: no form values, no hidden DOM)
    PageText {
        selection: bool,
    },
    SaveNote {
        title: String,
        url: String,
        text: String,
    },
    /// Phase 25: hand the chosen text of the active page to S as a research draft
    Research {
        title: String,
        url: String,
        text: String,
        related: bool,
    },
    AskPlan {
        task: String,
        question: String,
        content: String,
        url: Option<String>,
        target: Option<String>,
    },
    AskRun {
        token: String,
        digest: String,
    },
    AskDrop {
        token: String,
    },
    /// screenshot of the active tab's visible page, handed to S Vision Studio after the user confirmed
    Vision {},
    About {},
}
