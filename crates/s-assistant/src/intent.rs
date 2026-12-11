//! Local Intelligence: deterministic Turkish / English intent matching over a closed intent set. There is no model
//! here and it never pretends to be one. A request that does not match exactly one intent is **not** guessed: the
//! user gets suggestions. Entities (project / workspace / workflow) are matched against the user's own registered
//! names; an ambiguous name asks instead of picking.
use crate::host::Named;
use crate::tools::Range;

pub mod personal;

/// Phase 18: is this an explicit Personal Intelligence command (answered locally, never by a model)?
pub fn is_personal(text: &str) -> bool {
    let f = fold(text);
    let ws = words(&f);
    let cat = Catalog {
        projects: &[],
        workspaces: &[],
        workflows: &[],
        apps: &[],
        context_project: None,
    };
    // Phase 21: backup questions are answered from S's own records as well
    !ws.is_empty()
        && (backup(&ws).is_some()
            || developer(&f, &ws, &cat).is_some()
            || vision(&f, &ws).is_some()
            // Phase 25: a research request is a link to the Studio; the question is not sent to a chat model
            || research(text, &f, &ws).is_some()
            // Phase 26: a work session request is a link to the Session Studio
            || sessions(&f, &ws, &cat).is_some()
            || personal::resolve(text, &f, &ws, &cat).is_some())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    /// Phase 19: open one of S's unified centres (a link only; nothing happens on its own)
    OpenCenter {
        /// approvals | activity | privacy | plans
        view: &'static str,
    },
    /// Phase 21: S Backup — status rows and a link. No wording creates, removes or restores a backup.
    Backup {
        /// overview | create | library | restore
        view: &'static str,
    },
    /// Phase 22: Developer Hub — a summary, an empty terminal, or a run profile the user already confirmed
    Developer {
        /// tools | ports | docker | runs
        topic: &'static str,
    },
    OpenTerminal {
        project: Option<String>,
    },
    RunDevProfile {
        project: String,
        /// test | build | service
        kind: &'static str,
    },
    /// Phase 25: opens the Research Studio with the question filled in (`view` = new | sessions | report). A link
    /// only: no wording sends a query, opens a page or creates a research record; the plan is shown and approved
    /// in the Studio.
    Research {
        view: &'static str,
        /// quick | standard | deep | developer | academic
        mode: &'static str,
        question: Option<String>,
    },
    /// Phase 26: opens the Session Studio (`view` = continue | list | capture | preview; `project` = its newest
    /// session). A link only: no wording saves, restores or starts anything.
    Sessions {
        view: &'static str,
        project: Option<String>,
    },
    /// Phase 23: opens S Vision with a task preselected. A link only: no wording takes a picture or sends one.
    Vision {
        /// explain | error | region | translate | ui | summary | ocr
        task: &'static str,
    },
    SystemStatus,
    ResourceUsage,
    StorageTop,
    FindProject {
        query: Option<String>,
    },
    ProjectGit {
        project: String,
    },
    ProjectRuntime {
        project: String,
    },
    KnowledgeSearch {
        query: String,
    },
    AiSessions,
    /// Phase 15: S-orchestrated AI tasks (states only)
    AiTasks,
    /// Phase 15: a read-only task DRAFT for one dispatchable provider (the approval card only creates the draft)
    AiTaskDraft {
        provider: &'static str,
        project: Option<String>,
        task_type: &'static str,
        instructions: String,
    },
    /// Phase 15: graceful cancel of the only live / queued S task
    AiTaskCancel,
    FocusToday,
    WorkSummary {
        range: Range,
    },
    PrepareWorkspace {
        workspace: String,
    },
    AutomationPreview {
        workflow: String,
    },
    AutomationDraft {
        template: &'static str,
    },
    FocusStart {
        minutes: Option<u32>,
    },
    FocusPause,
    FocusResume,
    FocusStop,
    /// Phase 13: start a registered application (app key from the registry), optionally in a registered project
    LaunchApp {
        app: String,
        project: Option<String>,
    },
    /// Phase 13: open a registered project's folder (Phase 04 launch plan)
    OpenProject {
        project: String,
    },
    /// Phase 13: the current media session (GSMTC)
    Media {
        action: MediaCmd,
    },
    /// Phase 13: default output volume (0–100) and/or mute
    Volume {
        percent: Option<u32>,
        mute: Option<bool>,
    },
    // ── Phase 14: Windows Control Engine (values from closed sets, see tools::WIN_* lists) ──
    WinStatus {
        topic: &'static str,
    },
    FindFile {
        query: Option<String>,
        ext: Option<String>,
    },
    Brightness {
        percent: Option<u32>,
        delta: Option<i32>,
    },
    AppVolume {
        app: String,
        percent: Option<u32>,
        delta: Option<i32>,
    },
    Window {
        app: String,
        op: &'static str,
    },
    Power {
        op: &'static str,
        delay_minutes: Option<u32>,
    },
    Radio {
        radio: &'static str,
        on: bool,
    },
    Settings {
        page: &'static str,
    },
    Clipboard {
        text: String,
    },
    Screenshot {
        to: &'static str,
    },
    // ── Phase 18: Personal Intelligence (local only; never sent to a model) ──
    /// the approval card stores exactly `content` (category from a closed set)
    RememberMemory {
        content: String,
        category: &'static str,
        project: Option<String>,
    },
    RecallMemories {
        project: Option<String>,
        about_me: bool,
    },
    /// matched against the user's approved memories by the shell; 0 → not found, > 1 → choices
    ForgetMemory {
        query: String,
    },
    /// edits are made in Memory Studio (link)
    UpdateMemory {
        query: Option<String>,
    },
    PersonalBriefing,
    ProjectContinuity {
        project: Option<String>,
    },
    PersonalAnalytics {
        range: Range,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCmd {
    Play,
    Pause,
    Next,
    Previous,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    Intent(Intent),
    /// a known intent needs a project / workspace / workflow that was not named (or is ambiguous)
    NeedsEntity {
        intent: &'static str,
        entity: &'static str,
        candidates: Vec<Named>,
    },
    Unknown,
}

/// Lowercase, Turkish-aware ASCII folding (ı→i, ş→s, ğ→g, ü→u, ö→o, ç→c; İ→i).
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let m = match c {
            'İ' | 'I' | 'ı' | 'i' => 'i',
            'Ş' | 'ş' => 's',
            'Ğ' | 'ğ' => 'g',
            'Ü' | 'ü' => 'u',
            'Ö' | 'ö' => 'o',
            'Ç' | 'ç' => 'c',
            'Â' | 'â' => 'a',
            'Î' | 'î' => 'i',
            'Û' | 'û' => 'u',
            c => {
                for l in c.to_lowercase() {
                    out.push(if l.is_alphanumeric() || l == ' ' {
                        l
                    } else {
                        ' '
                    });
                }
                continue;
            }
        };
        out.push(m);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn words(f: &str) -> Vec<&str> {
    f.split(' ').filter(|w| !w.is_empty()).collect()
}

/// any word starts with one of the stems (Turkish suffixes: "projemin", "belgelerde", "durumu")
/// "onay merkezi", "bekleyen onaylar", "approval center", "etkinlik merkezi", "gizlilik merkezi", "çalışma planları"
/// Phase 21: anything about S's backups. "geri yükle" / "restore" only opens the Restore view.
fn backup(ws: &[&str]) -> Option<&'static str> {
    if !has(ws, &["yedek", "yedeg", "yedegi", "backup"]) {
        return None;
    }
    // "back up my project" is not something S does: only S's own data, or no object at all
    if has(
        ws,
        &[
            "proje",
            "project",
            "disk",
            "bilgisayar",
            "computer",
            "klasor",
            "folder",
        ],
    ) {
        return None;
    }
    Some(if has(ws, &["geri", "restore"]) {
        "restore"
    } else if has(ws, &["goster", "listele", "show", "list"]) {
        "library"
    } else if has(
        ws,
        &[
            "hazirla", "olustur", "yedekle", "plan", "create", "make", "prepare",
        ],
    ) && !has(ws, &["durum", "status", "zaman", "when"])
    {
        "create"
    } else {
        "overview"
    })
}

/// Phase 23: short requests about what is on the screen or in an image.
fn vision(f: &str, ws: &[&str]) -> Option<Resolution> {
    // a long text is a question of its own, not a request to look at something
    if ws.len() > 9 {
        return None;
    }
    let look = has(
        ws,
        &[
            "incele",
            "acikla",
            "bak",
            "analiz",
            "degerlendir",
            "yorumla",
            "look",
            "explain",
            "analy",
            "inspect",
            "review",
            "check",
            "describe",
        ],
    );
    let this = phrase(f, &["bu", "su", "this", "the", "secili", "selected"])
        || has(ws, &["sectig", "ekranda"]);
    let sum = has(ws, &["ozetle", "summar"]);
    let image = has(
        ws,
        &[
            "goruntu",
            "gorsel",
            "resm",
            "resim",
            "image",
            "picture",
            "screenshot",
        ],
    );
    let task = if this
        && has(ws, &["metn", "metin", "yazi", "text"])
        && has(ws, &["cevir", "translate"])
    {
        "translate"
    } else if has(ws, &["ekrandaki"])
        && has(ws, &["metn", "metin", "yazi"])
        && has(ws, &["oku", "kopyala", "al"])
        || phrase(
            f,
            &[
                "read the text on my screen",
                "read the text on the screen",
                "copy the text on the screen",
            ],
        )
    {
        "ocr"
    } else if phrase(
        f,
        &[
            "bu hata nedir",
            "bu hata ne",
            "what is this error",
            "what s this error",
        ],
    ) || (look && this && has(ws, &["hata", "error"]))
    {
        "error"
    } else if (look && this && has(ws, &["alan", "bolge", "area", "region"]))
        || phrase(
            f,
            &[
                "ekran alani sec",
                "select a screen region",
                "capture a region",
            ],
        )
    {
        "region"
    } else if look && this && (has(ws, &["arayuz", "interface"]) || phrase(f, &["ui"])) {
        "ui"
    } else if sum && image && (this || ws.len() <= 2) {
        "summary"
    } else if look
        && (ws.iter().any(|w| ["ekranimi", "ekrani"].contains(w))
            || phrase(f, &["my screen", "the screen"]))
        || (look && this && image)
    {
        "explain"
    } else {
        return None;
    };
    Some(Resolution::Intent(Intent::Vision { task }))
}

/// Phase 26: saved work sessions ("çalışma oturumu / ortamı", "work session"). AI, Focus and chat sessions are other
/// things: their words keep their own meaning.
fn sessions(f: &str, ws: &[&str], cat: &Catalog<'_>) -> Option<Resolution> {
    if has(
        ws,
        &["claude", "codex", "focus", "odak", "ai", "gorev", "task"],
    ) {
        return None;
    }
    // stems: Turkish suffixes follow ("çalışma oturumumu")
    let named = [
        "calisma oturum",
        "calisma ortam",
        "arastirma oturum",
        "arastirma ortam",
        "work session",
        "working session",
        "work environment",
        "session studio",
    ]
    .iter()
    .any(|p| f.contains(p))
        || has(ws, &["session"])
            && has(
                ws,
                &[
                    "son", "last", "my", "kaydet", "save", "geri", "restore", "goster", "show",
                ],
            );
    let go_on = (has(ws, &["proje", "projesi", "projesine", "project"])
        && has(ws, &["devam", "continue", "resume"]))
        || phrase(f, &["kaldigim yer", "where i left off"]);
    if !named && !go_on {
        return None;
    }
    let is = |view, project| Some(Resolution::Intent(Intent::Sessions { view, project }));
    if has(ws, &["kaydet", "save", "kaydedelim", "sakla"]) {
        return is("capture", None);
    }
    let project = match match_entity(f, cat.projects) {
        EntityMatch::One(id) => Some(id),
        _ => None,
    };
    if has(
        ws,
        &[
            "hazirla", "ac", "acmak", "devam", "geri", "yukle", "plan", "prepare", "open",
            "restore", "continue", "resume", "baslat",
        ],
    ) {
        return if go_on && project.is_none() && !named {
            is("continue", None)
        } else {
            is("preview", project)
        };
    }
    is(
        if project.is_some() {
            "list"
        } else {
            "continue"
        },
        None,
    )
}

/// Phase 25: research wording. The question is passed to the Studio as the user wrote it (they edit it there).
fn research(text: &str, f: &str, ws: &[&str]) -> Option<Resolution> {
    // "Codex'e araştırma görevi ver" belongs to AI tasks
    if has(ws, &["claude", "codex", "gorev", "task"]) {
        return None;
    }
    let verb = has(ws, &["arastir", "research"])
        || phrase(
            f,
            &[
                "find papers",
                "find scientific papers",
                "find the official documentation",
                "find official documentation",
                "find official docs",
                "resmi dokumantasyonu bul",
                "resmi belgeleri bul",
                "bilimsel makale bul",
                "bilimsel makaleler bul",
            ],
        )
        || (has(ws, &["belgelerini", "dokumantasyonunu", "makaleleri"]) && has(ws, &["bul"]));
    if !verb {
        return None;
    }
    let is = |view, mode, question: Option<String>| {
        Some(Resolution::Intent(Intent::Research {
            view,
            mode,
            question,
        }))
    };
    let mine = has(
        ws,
        &[
            "son",
            "last",
            "latest",
            "arastirmalarim",
            "arastirmami",
            "my",
        ],
    );
    if has(ws, &["knowledge", "bilgi"]) && has(ws, &["kaydet", "save"]) {
        return is("report", "standard", None);
    }
    if mine && has(ws, &["goster", "show", "list", "ac", "open"]) && ws.len() <= 6 {
        return is("sessions", "standard", None);
    }
    let mode = if has(
        ws,
        &[
            "bilimsel",
            "akademik",
            "makale",
            "academic",
            "paper",
            "scholarly",
            "scientific",
        ],
    ) {
        "academic"
    } else if has(
        ws,
        &[
            "dokumantasyon",
            "belgeler",
            "docs",
            "documentation",
            "github",
            "kutuphane",
            "library",
            "api",
        ],
    ) {
        "developer"
    } else if has(ws, &["derin", "kapsamli", "deep", "thorough"]) {
        "deep"
    } else {
        "standard"
    };
    let q: String = text.trim().chars().take(500).collect();
    is("new", mode, (q.chars().count() >= 3).then_some(q))
}

/// Phase 22: explicit developer wording only. No wording carries a command, a program or an argument.
fn developer(f: &str, ws: &[&str], cat: &Catalog<'_>) -> Option<Resolution> {
    let is = |i: Intent| Some(Resolution::Intent(i));
    // "give Codex a task to fix the tests" belongs to AI tasks
    if has(ws, &["claude", "codex", "gorev", "task"]) {
        return None;
    }
    let ambiguous = |intent, c| {
        Some(Resolution::NeedsEntity {
            intent,
            entity: "project",
            candidates: c,
        })
    };
    let target = match_entity(f, cat.projects);
    let ask = has(
        ws,
        &[
            "goster", "listele", "show", "list", "durum", "status", "hangi", "which", "what",
        ],
    );
    if has(ws, &["terminal"])
        && ws.iter().any(|w| ["ac", "acar", "open"].contains(w))
        && !phrase(f, &["windows terminal"])
    {
        return match target {
            EntityMatch::One(p) => is(Intent::OpenTerminal { project: Some(p) }),
            EntityMatch::Ambiguous(c) => ambiguous("openTerminal", c),
            EntityMatch::None => is(Intent::OpenTerminal {
                project: cat.context_project.map(str::to_owned),
            }),
        };
    }
    // "run … in the terminal" / "terminalde … çalıştır": S types nothing into a terminal, and offering to start the
    // Windows Terminal app instead would look as if it did
    if !phrase(f, &["windows terminal"])
        && (has(ws, &["terminalde", "terminale", "terminalin"])
            || phrase(f, &["in the terminal", "in terminal", "in a terminal"]))
        && has(
            ws,
            &[
                "calistir", "yaz", "run", "type", "execute", "start", "baslat",
            ],
        )
    {
        return Some(Resolution::Unknown);
    }
    let kind = if has(ws, &["test"]) {
        Some("test")
    } else if has(ws, &["build", "derleme"]) {
        Some("build")
    } else if has(ws, &["servis", "service", "sunucu", "server"]) {
        Some("service")
    } else {
        None
    };
    if let Some(kind) = kind
        && has(ws, &["profil"])
        && has(
            ws,
            &["hazirla", "calistir", "baslat", "run", "start", "prepare"],
        )
    {
        return match (target, cat.context_project) {
            (EntityMatch::One(project), _) => is(Intent::RunDevProfile { project, kind }),
            (EntityMatch::Ambiguous(c), _) => ambiguous("runDevProfile", c),
            (EntityMatch::None, Some(p)) => is(Intent::RunDevProfile {
                project: p.to_owned(),
                kind,
            }),
            _ => ambiguous(
                "runDevProfile",
                cat.projects.iter().take(8).cloned().collect(),
            ),
        };
    }
    let topic = if has(
        ws,
        &["gelistirme", "gelistirici", "developer", "development"],
    ) && has(ws, &["arac", "tool"])
    {
        "tools"
    } else if ask && has(ws, &["docker"]) && !has(ws, &["nasil", "how"]) {
        "docker"
    } else if ws
        .iter()
        .any(|w| ["portlar", "portlari", "ports", "port"].contains(w))
        && (ask || has(ws, &["kullanil", "used"]))
        && matches!(target, EntityMatch::None)
        && !has(ws, &["proje", "project"])
    {
        "ports"
    } else if matches!(kind, Some("test" | "build"))
        && has(ws, &["son", "last", "latest"])
        && has(ws, &["sonuc", "sonucu", "result"])
    {
        "runs"
    } else {
        return None;
    };
    is(Intent::Developer { topic })
}

fn center(f: &str) -> Option<&'static str> {
    // word-start match: "onay merkezini", "approval centre(s)" (Turkish suffixes follow the stem)
    let stem = |f: &str, ps: &[&str]| {
        let padded = format!(" {f}");
        ps.iter().any(|p| padded.contains(&format!(" {p}")))
    };
    if stem(
        f,
        &[
            "onay merkez",
            "bekleyen onay",
            "approval center",
            "approvals center",
            "pending approval",
        ],
    ) {
        Some("approvals")
    } else if stem(
        f,
        &[
            "etkinlik merkez",
            "bildirim merkez",
            "activity center",
            "notification center",
        ],
    ) {
        Some("activity")
    } else if stem(f, &["gizlilik merkez", "privacy center"]) {
        Some("privacy")
    } else if stem(
        f,
        &[
            "calisma plani sablon",
            "calisma planlari",
            "workflow template",
            "session template",
            "oturum sablon",
        ],
    ) {
        Some("plans")
    } else {
        None
    }
}

fn has(ws: &[&str], stems: &[&str]) -> bool {
    ws.iter().any(|w| stems.iter().any(|s| w.starts_with(s)))
}
/// exact word or phrase (folded) present
fn phrase(f: &str, ps: &[&str]) -> bool {
    let padded = format!(" {f} ");
    ps.iter().any(|p| padded.contains(&format!(" {p} ")))
}

/// Best entity match: the longest registered name contained in the text (as whole words). Ties → ambiguous.
pub fn match_entity(f: &str, items: &[Named]) -> EntityMatch {
    let padded = format!(" {f} ");
    let mut best: Vec<&Named> = vec![];
    let mut best_len = 0;
    for it in items {
        let n = fold(&it.name);
        if n.is_empty() {
            continue;
        }
        // one-letter names ("S") only when the text says it is a project: "s projesinde", "s project"
        if n.chars().count() < 2 {
            if padded.contains(&format!(" {n} proje")) || padded.contains(&format!(" {n} project"))
            {
                if best_len < 1 {
                    best_len = 1;
                    best = vec![it];
                } else if best_len == 1 {
                    best.push(it);
                }
            }
            continue;
        }
        let hit = padded.contains(&format!(" {n} "))
            // possessive / case suffixes: "afet360'ın" folds to "afet360 in"; "projeyi" etc.
            || padded.contains(&format!(" {n}"));
        if hit {
            let l = n.chars().count();
            if l > best_len {
                best_len = l;
                best = vec![it];
            } else if l == best_len {
                best.push(it);
            }
        }
    }
    match best.len() {
        0 => EntityMatch::None,
        1 => EntityMatch::One(best[0].id.clone()),
        _ => EntityMatch::Ambiguous(best.into_iter().cloned().collect()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityMatch {
    None,
    One(String),
    Ambiguous(Vec<Named>),
}

pub struct Catalog<'a> {
    pub projects: &'a [Named],
    pub workspaces: &'a [Named],
    pub workflows: &'a [Named],
    /// registered, available applications (app key + label / aliases) — Phase 13
    pub apps: &'a [Named],
    /// project selected as context in the UI (used when the text names none)
    pub context_project: Option<&'a str>,
}

/// Spoken application names the Windows-control intents recognise (the shell matches them to open audio sessions
/// or windows by executable name; nothing is started).
const APP_NAMES: [&str; 12] = [
    "vs code",
    "vscode",
    "visual studio code",
    "chrome",
    "edge",
    "firefox",
    "discord",
    "spotify",
    "unity",
    "teams",
    "terminal",
    "dosya gezgini",
];

fn app_named(f: &str, cat: &Catalog<'_>) -> Option<String> {
    let padded = format!(" {f} ");
    if let Some(n) = APP_NAMES
        .iter()
        .filter(|n| padded.contains(&format!(" {n}")))
        .max_by_key(|n| n.len())
    {
        return Some((*n).to_string());
    }
    // a registered application's name ("Claude", "Unity Hub") — by name only
    cat.apps
        .iter()
        .map(|a| fold(&a.name))
        .filter(|n| n.chars().count() >= 3 && padded.contains(&format!(" {n}")))
        .max_by_key(|n| n.len())
}

fn pct_of(ws: &[&str]) -> Option<u32> {
    ws.iter()
        .filter_map(|w| w.parse::<u32>().ok())
        .find(|n| *n <= 100)
        .or_else(|| spoken_pct(ws))
}

/// A percentage in words ("yüzde otuz beş", "thirty five percent"). Only next to the percent word: "on" and "bir" are
/// ordinary words everywhere else.
fn spoken_pct(ws: &[&str]) -> Option<u32> {
    const TENS: [(&str, &str); 9] = [
        ("on", "ten"),
        ("yirmi", "twenty"),
        ("otuz", "thirty"),
        ("kirk", "forty"),
        ("elli", "fifty"),
        ("altmis", "sixty"),
        ("yetmis", "seventy"),
        ("seksen", "eighty"),
        ("doksan", "ninety"),
    ];
    const ONES: [(&str, &str); 9] = [
        ("bir", "one"),
        ("iki", "two"),
        ("uc", "three"),
        ("dort", "four"),
        ("bes", "five"),
        ("alti", "six"),
        ("yedi", "seven"),
        ("sekiz", "eight"),
        ("dokuz", "nine"),
    ];
    let at = |l: &[(&str, &str)], w: Option<&&str>, tr: bool| {
        let w = *w?;
        l.iter()
            .position(|(a, b)| w == if tr { *a } else { *b })
            .map(|i| i as u32 + 1)
    };
    if let Some(i) = ws.iter().position(|w| *w == "yuzde") {
        if ws.get(i + 1) == Some(&"yuz") {
            return Some(100);
        }
        if ws.get(i + 1) == Some(&"sifir") {
            return Some(0);
        }
        return match at(&TENS, ws.get(i + 1), true) {
            Some(t) => Some(t * 10 + at(&ONES, ws.get(i + 2), true).unwrap_or(0)),
            None => at(&ONES, ws.get(i + 1), true),
        };
    }
    let i = ws.iter().position(|w| *w == "percent")?;
    let prev = |n: usize| i.checked_sub(n).and_then(|k| ws.get(k));
    if prev(1) == Some(&"hundred") {
        return Some(100);
    }
    if let Some(t) = at(&TENS, prev(1), false) {
        return Some(t * 10);
    }
    // a lone or unknown word before the unit ("hundred five") is not guessed
    let o = at(&ONES, prev(1), false)?;
    match prev(2) {
        Some(&"hundred") | Some(&"and") => None,
        w => Some(
            at(&TENS, w, false)
                .filter(|t| *t > 1)
                .map_or(o, |t| t * 10 + o),
        ),
    }
}

fn direction(ws: &[&str]) -> Option<i32> {
    if has(
        ws,
        &[
            "artir", "arttir", "yukselt", "ac", "increase", "raise", "up", "louder", "brighter",
            "acik",
        ],
    ) {
        Some(20)
    } else if has(
        ws,
        &[
            "azalt", "dusur", "kis", "decrease", "lower", "down", "quieter", "dimmer", "karart",
        ],
    ) {
        Some(-20)
    } else {
        None
    }
}

/// "bir saat sonra", "1 saat sonra", "30 dakika sonra", "in an hour", "in 30 minutes"
fn delay(f: &str, ws: &[&str]) -> Option<u32> {
    if phrase(
        f,
        &[
            "bir saat sonra",
            "in an hour",
            "in one hour",
            "1 saat sonra",
        ],
    ) {
        return Some(60);
    }
    for (i, w) in ws.iter().enumerate() {
        if let Ok(n) = w.parse::<u32>() {
            let unit = ws.get(i + 1).copied().unwrap_or("");
            if (1..=24).contains(&n) && (unit.starts_with("saat") || unit.starts_with("hour")) {
                return Some(n * 60);
            }
            if (1..=1440).contains(&n)
                && ["dk", "dakika", "min", "minute"]
                    .iter()
                    .any(|u| unit.starts_with(u))
            {
                return Some(n);
            }
        }
    }
    None
}

/// The text after a colon or inside quotes, as the user typed it ("Bu metni panoya kopyala: merhaba").
fn quoted(text: &str) -> Option<String> {
    for (a, b) in [('"', '"'), ('“', '”'), ('\'', '\''), ('«', '»')] {
        if let (Some(i), Some(j)) = (text.find(a), text.rfind(b))
            && j > i + a.len_utf8()
        {
            return Some(text[i + a.len_utf8()..j].to_string());
        }
    }
    text.split_once(':')
        .map(|(_, t)| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

fn control(text: &str, f: &str, ws: &[&str], cat: &Catalog<'_>) -> Option<Resolution> {
    let it = |i: Intent| Some(Resolution::Intent(i));
    let open = has(ws, &["ac", "goster", "open", "show"]);
    // Windows Settings pages (fixed list)
    if has(ws, &["ayar", "settings"]) {
        const PAGES: [(&[&str], &str); 19] = [
            (&["gece", "night"], "nightLight"),
            (&["ses", "sound", "audio"], "sound"),
            (&["ekran", "display", "monitor"], "display"),
            (&["bluetooth"], "bluetooth"),
            (&["wifi", "kablosuz", "wireless"], "wifi"),
            (&["vpn"], "vpn"),
            (&["ag", "network", "internet"], "networkStatus"),
            (&["pil", "batarya", "battery"], "battery"),
            (&["guc", "power", "uyku", "sleep"], "power"),
            (&["depolama", "storage", "disk"], "storage"),
            (&["bildirim", "notification"], "notifications"),
            (&["varsayilan", "default"], "defaultApps"),
            (&["uygulama", "apps"], "apps"),
            (&["guncelle", "update"], "windowsUpdate"),
            (&["erisilebilir", "accessibility"], "accessibility"),
            (
                &["kisisellestir", "personaliz", "tema", "theme"],
                "personalization",
            ),
            (&["konum", "location"], "location"),
            (&["gizlilik", "privacy"], "privacy"),
            (&["guvenlik", "security", "defender"], "windowsSecurity"),
        ];
        if let Some((_, page)) = PAGES.iter().find(|(stems, _)| has(ws, stems)) {
            return it(Intent::Settings { page });
        }
    }
    // screenshot (once, user-triggered)
    if phrase(f, &["ekran goruntusu", "ekran resmi", "screen shot"]) || has(ws, &["screenshot"]) {
        let to = if has(ws, &["kaydet", "save", "dosya", "file"]) {
            "file"
        } else {
            "clipboard"
        };
        return it(Intent::Screenshot { to });
    }
    // clipboard write (the text the user typed; the clipboard is never read here)
    if has(ws, &["pano", "clipboard"])
        && has(ws, &["kopyala", "copy", "yaz", "put"])
        && let Some(t) = quoted(text)
    {
        return it(Intent::Clipboard {
            text: t.chars().take(4000).collect(),
        });
    }
    // power (an explicit verb; shutdown / restart also need a computer word or a time)
    let computer = has(ws, &["bilgisayar", "pc", "computer", "makine", "sistem"]);
    let d = delay(f, ws);
    if has(ws, &["iptal", "cancel", "vazgec"])
        && has(
            ws,
            &[
                "kapatma", "kapanma", "shutdown", "restart", "yeniden", "guc", "power",
            ],
        )
    {
        return it(Intent::Power {
            op: "cancel",
            delay_minutes: None,
        });
    }
    if phrase(f, &["yeniden baslat", "restart", "reboot"])
        && (computer || d.is_some() || ws.len() <= 4)
    {
        return it(Intent::Power {
            op: "restart",
            delay_minutes: d,
        });
    }
    if (has(ws, &["kilitle", "lock"])) && !has(ws, &["kilidini", "unlock"]) {
        return it(Intent::Power {
            op: "lock",
            delay_minutes: None,
        });
    }
    if phrase(f, &["hazirda beklet", "hibernate"]) {
        return it(Intent::Power {
            op: "hibernate",
            delay_minutes: None,
        });
    }
    if (has(ws, &["uyut", "uyku"]) || phrase(f, &["sleep"]))
        && (computer || ws.len() <= 4)
        && !has(ws, &["ayar"])
    {
        return it(Intent::Power {
            op: "sleep",
            delay_minutes: None,
        });
    }
    if (has(ws, &["kapat", "shut"]) || phrase(f, &["power off", "turn off the computer"]))
        && computer
    {
        return it(Intent::Power {
            op: "shutdown",
            delay_minutes: d,
        });
    }
    // radios
    let wifi = has(ws, &["wifi"]) || phrase(f, &["wi fi", "kablosuz"]);
    let bt = has(ws, &["bluetooth"]);
    if wifi || bt {
        let radio = if bt && !wifi { "bluetooth" } else { "wifi" };
        if has(ws, &["kapat", "off", "disable", "devre"]) {
            return it(Intent::Radio { radio, on: false });
        }
        if ws
            .iter()
            .any(|w| ["ac", "acin", "on", "enable", "etkinlestir"].contains(w))
        {
            return it(Intent::Radio { radio, on: true });
        }
        return it(Intent::WinStatus {
            topic: if radio == "bluetooth" {
                "bluetooth"
            } else {
                "network"
            },
        });
    }
    if phrase(
        f,
        &[
            "hangi aga bagliyim",
            "which network",
            "what network",
            "ag durumu",
            "network status",
        ],
    ) {
        return it(Intent::WinStatus { topic: "network" });
    }
    if has(ws, &["kulaklig", "kulakli", "headset", "headphone"]) && has(ws, &["bagli", "connected"])
    {
        return it(Intent::WinStatus { topic: "bluetooth" });
    }
    // brightness
    if has(ws, &["parlakl", "brightness"]) {
        let p = pct_of(ws);
        let dl = if p.is_none() { direction(ws) } else { None };
        if p.is_some() || dl.is_some() {
            return it(Intent::Brightness {
                percent: p,
                delta: dl,
            });
        }
        return it(Intent::WinStatus { topic: "display" });
    }
    // per-app volume ("Spotify'ın sesini azalt", "Chrome sesini 25 yap")
    let vol = ws
        .iter()
        .any(|w| w.starts_with("ses") || ["volume", "sound"].contains(w));
    if vol && let Some(app) = app_named(f, cat) {
        let p = pct_of(ws);
        let dl = if p.is_none() { direction(ws) } else { None };
        if p.is_some() || dl.is_some() {
            return it(Intent::AppVolume {
                app,
                percent: p,
                delta: dl,
            });
        }
    }
    // window arrangement (needs an application name; "bu pencere" alone is ambiguous → ask)
    let op = if phrase(f, &["one getir", "on plana", "bring to front"])
        || has(ws, &["focus"]) && has(ws, &["pencere", "window"])
    {
        Some("focus")
    } else if has(ws, &["kucult", "minimize", "minimise"]) {
        Some("minimize")
    } else if has(ws, &["buyut", "maximize", "maximise", "tam ekran"]) {
        Some("maximize")
    } else if has(ws, &["soluna", "sola", "left"])
        && has(ws, &["yerlestir", "tasi", "snap", "move", "put", "yasla"])
    {
        Some("snapLeft")
    } else if has(ws, &["sagina", "saga", "right"])
        && has(ws, &["yerlestir", "tasi", "snap", "move", "put", "yasla"])
    {
        Some("snapRight")
    } else if has(ws, &["ortala", "center", "centre"]) {
        Some("center")
    } else if phrase(
        f,
        &[
            "ikinci ekrana",
            "diger ekrana",
            "other monitor",
            "next monitor",
            "second screen",
            "other screen",
            "second monitor",
        ],
    ) {
        Some("nextMonitor")
    } else {
        None
    };
    if let Some(op) = op {
        return match app_named(f, cat) {
            Some(app) => it(Intent::Window { app, op }),
            None => Some(Resolution::NeedsEntity {
                intent: "window",
                entity: "app",
                candidates: Vec::new(),
            }),
        };
    }
    // status questions
    if phrase(
        f,
        &[
            "monitorlerimi goster",
            "show my monitors",
            "ekranlarimi goster",
            "monitorler",
        ],
    ) {
        return it(Intent::WinStatus { topic: "display" });
    }
    if (has(ws, &["ses"]) && has(ws, &["cihaz", "aygit"]))
        || phrase(f, &["audio device", "output device"])
    {
        return it(Intent::WinStatus { topic: "audio" });
    }
    if has(ws, &["pil", "batarya", "battery"])
        && (has(
            ws,
            &["ne", "kac", "kaldi", "how", "much", "durum", "status"],
        ) || open)
    {
        return it(Intent::WinStatus { topic: "battery" });
    }
    if phrase(f, &["guc planini goster", "guc plani", "power plan"]) {
        return it(Intent::WinStatus { topic: "power" });
    }
    // file search in authorised folders ("yetkilendirdiğim PDF dosyasını bul")
    if has(ws, &["bul", "find", "ara", "search"])
        && has(
            ws,
            &["dosya", "file", "pdf", "docx", "xlsx", "pptx", "belge"],
        )
    {
        const EXTS: [&str; 10] = [
            "pdf", "docx", "xlsx", "pptx", "txt", "md", "png", "jpg", "zip", "csv",
        ];
        let ext = ws.iter().find_map(|w| {
            EXTS.iter()
                .find(|e| w.starts_with(*e))
                .map(|e| e.to_string())
        });
        let query = quoted(text).map(|q| q.chars().take(80).collect());
        if ext.is_some() || query.is_some() {
            return it(Intent::FindFile { query, ext });
        }
    }
    None
}

fn minutes(ws: &[&str]) -> Option<u32> {
    // "25 dk", "50 dakika", "90 min", "45 minutes"
    for (i, w) in ws.iter().enumerate() {
        if let Ok(n) = w.parse::<u32>() {
            let unit = ws.get(i + 1).copied().unwrap_or("");
            if [
                "dk",
                "dakika",
                "dakikalik",
                "min",
                "mins",
                "minute",
                "minutes",
            ]
            .iter()
            .any(|u| unit.starts_with(u))
                && (5..=180).contains(&n)
            {
                return Some(n);
            }
        }
    }
    None
}

/// A question S asked ("which project?") that the user's next message may answer. Kept in memory only.
#[derive(Debug, Clone)]
pub struct Question {
    /// the request that could not be resolved
    pub text: String,
    pub entity: &'static str,
    pub candidates: Vec<Named>,
}

/// The one candidate a short reply means: its name, its exact number or an ordinal. None = not an answer.
fn chosen<'a>(reply: &str, c: &'a [Named]) -> Option<&'a Named> {
    const ORD: [&[&str]; 8] = [
        &[
            "1",
            "bir",
            "birinci",
            "birincisi",
            "ilk",
            "ilki",
            "first",
            "one",
        ],
        &["2", "iki", "ikinci", "ikincisi", "second", "two"],
        &["3", "uc", "ucuncu", "ucuncusu", "third", "three"],
        &["4", "dort", "dorduncu", "dorduncusu", "fourth", "four"],
        &["5", "bes", "besinci", "besincisi", "fifth", "five"],
        &["6", "alti", "altinci", "altincisi", "sixth", "six"],
        &["7", "yedi", "yedinci", "yedincisi", "seventh", "seven"],
        &["8", "sekiz", "sekizinci", "sekizincisi", "eighth", "eight"],
    ];
    let f = fold(reply);
    let ws = words(&f);
    if ws.is_empty() || ws.len() > 6 {
        return None;
    }
    let clean = ws.join(" ");
    // a full name wins over everything ("2" may be a name); two records with one name stay ambiguous
    let same: Vec<_> = c
        .iter()
        .filter(|n| words(&fold(&n.name)).join(" ") == clean)
        .collect();
    match same.len() {
        1 => return Some(same[0]),
        0 => {}
        _ => return None,
    }
    if ws.len() <= 2 {
        let hits: Vec<usize> = (0..ORD.len())
            .filter(|i| ORD[*i].contains(&ws[0]))
            .collect();
        let filler = ws.len() == 1 || ["olan", "one", "proje", "project"].contains(&ws[1]);
        if let ([i], true) = (hits.as_slice(), filler) {
            return c.get(*i);
        }
    }
    match match_entity(&f, c) {
        EntityMatch::One(id) => c.iter().find(|n| n.id == id),
        _ => None,
    }
}

/// Resolve `text`, reading it as the answer to `q` when it is not a request of its own. The first request is then
/// resolved again with only the chosen record, so every rule and approval of that request still applies.
pub fn resolve_reply(text: &str, q: Option<&Question>, cat: &Catalog<'_>) -> Resolution {
    let r = resolve(text, cat);
    // the full name of an offered candidate is the answer, even when it also reads like a request of its own
    let f = fold(text);
    let exact = |q: &Question| q.candidates.iter().any(|c| fold(&c.name) == f);
    let Some(q) = q.filter(|q| r == Resolution::Unknown || exact(q)) else {
        return r;
    };
    let Some(n) = chosen(text, &q.candidates) else {
        return r;
    };
    let one = std::slice::from_ref(n);
    let named = format!("{} {}", q.text, n.name);
    match q.entity {
        // the project is passed as the selected one, so its name never becomes part of the user's own text
        "project" => resolve(
            &q.text,
            &Catalog {
                projects: one,
                context_project: Some(&n.id),
                ..*cat
            },
        ),
        "workspace" => resolve(
            &named,
            &Catalog {
                workspaces: one,
                ..*cat
            },
        ),
        "workflow" => resolve(
            &named,
            &Catalog {
                workflows: one,
                ..*cat
            },
        ),
        "app" => resolve(&named, &Catalog { apps: one, ..*cat }),
        "template" => resolve(&named, cat),
        // a memory is never deleted through a short reply; the user names it in full
        _ => r,
    }
}

/// (template id, Turkish name, English name, words that mean it). Exactly one match is used; otherwise S asks.
type TemplateWords = (
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);
const TEMPLATE_WORDS: [TemplateWords; 6] = [
    (
        "developmentStart",
        "Geliştirme başlangıcı",
        "Development start",
        &["gelistirme", "development"],
    ),
    (
        "memoryWatch",
        "Bellek uyarısı",
        "Memory alert",
        &["bellek", "bellegi", "ram", "memory"],
    ),
    (
        "aiSessionCompleted",
        "AI oturumu tamamlandı",
        "AI session completed",
        &["ai", "claude", "codex"],
    ),
    (
        "studySession",
        "Ders oturumu",
        "Study session",
        &["ders", "study"],
    ),
    (
        "storageCheck",
        "Depolama kontrolü",
        "Storage check",
        &["depolama", "disk", "storage"],
    ),
    (
        "projectKnowledge",
        "Proje bilgisi",
        "Project knowledge",
        &["bilgi", "knowledge"],
    ),
];

pub fn resolve(text: &str, cat: &Catalog<'_>) -> Resolution {
    let f = fold(text);
    let ws = words(&f);
    if ws.is_empty() {
        return Resolution::Unknown;
    }
    let project = || match match_entity(&f, cat.projects) {
        EntityMatch::One(id) => Ok(id),
        EntityMatch::Ambiguous(c) => Err(c),
        EntityMatch::None => cat.context_project.map(str::to_owned).ok_or_default(),
    };
    let need =
        |intent: &'static str, entity: &'static str, c: Vec<Named>| Resolution::NeedsEntity {
            intent,
            entity,
            candidates: c,
        };

    // ── Phase 18: Personal Intelligence (explicit wording only; before everything else) ──
    if let Some(r) = personal::resolve(text, &f, &ws, cat) {
        return r;
    }
    // ── Phase 21: S Backup ──
    if let Some(view) = backup(&ws) {
        return Resolution::Intent(Intent::Backup { view });
    }
    // ── Phase 23: S Vision ──
    if let Some(r) = vision(&f, &ws) {
        return r;
    }
    // ── Phase 26: S Session Studio (a link only) — before research: "araştırma ortamımı hazırla" ──
    if let Some(r) = sessions(&f, &ws, cat) {
        return r;
    }
    // ── Phase 25: S Web Intelligence (a link to the Studio only) ──
    if let Some(r) = research(text, &f, &ws) {
        return r;
    }
    // ── Phase 22: Developer Hub ──
    if let Some(r) = developer(&f, &ws, cat) {
        return r;
    }
    // ── Phase 19: S's unified centres (explicit names only) ──
    if let Some(view) = center(&f) {
        return Resolution::Intent(Intent::OpenCenter { view });
    }
    let focus = has(&ws, &["focus", "odak", "pomodoro"]);
    // ── Focus actions (explicit verbs only) ──
    if focus || phrase(&f, &["mola ver"]) {
        if has(&ws, &["duraklat", "pause", "beklet"]) {
            return Resolution::Intent(Intent::FocusPause);
        }
        if has(&ws, &["devam", "resume", "surdur"]) {
            return Resolution::Intent(Intent::FocusResume);
        }
        if has(
            &ws,
            &[
                "bitir",
                "durdur",
                "stop",
                "sonlandir",
                "end",
                "iptal",
                "cancel",
            ],
        ) {
            return Resolution::Intent(Intent::FocusStop);
        }
        if has(&ws, &["baslat", "start", "begin", "basla"]) {
            return Resolution::Intent(Intent::FocusStart {
                minutes: minutes(&ws),
            });
        }
    }
    // ── Phase 15: AI tasks (before Windows control / launch: "Claude'a görev ver" is not "start Claude") ──
    if let Some(r) = ai_task(text, &f, &ws, cat) {
        return r;
    }
    // ── Phase 14: Windows control (before volume / launch: "ses ayarlarını aç" opens Settings, not unmute) ──
    if let Some(r) = control(text, &f, &ws, cat) {
        return r;
    }
    // ── Phase 13: volume / media (before app launch: "sesi aç" is unmute, not "open") ──
    let vol = ws
        .iter()
        .any(|w| ["ses", "sesi", "sesini", "volume", "sound", "hoparlor"].contains(w));
    if vol {
        let pct = pct_of(&ws);
        let mute = if has(&ws, &["kapat", "sustur", "mute", "sessiz"]) && !phrase(&f, &["unmute"]) {
            Some(true)
        } else if ws.iter().any(|w| ["ac", "unmute", "acin"].contains(w)) && pct.is_none() {
            Some(false)
        } else {
            None
        };
        if pct.is_some() || mute.is_some() {
            return Resolution::Intent(Intent::Volume { percent: pct, mute });
        }
    }
    // Turkish suffixes vary (şarkıya, şarkıyı, müziği, parçaya): match the stems; a player name alone is not
    // enough — an action word is still required below ("Spotify'ı aç" stays an app launch)
    let media = ws.iter().any(|w| {
        [
            "muzi", "sarki", "parca", "music", "song", "track", "medya", "media",
        ]
        .iter()
        .any(|stem| w.starts_with(stem))
            || ["spotify", "youtube"].contains(w)
    });
    if media {
        let action = if has(&ws, &["sonraki", "next", "atla", "skip", "gec"]) {
            Some(MediaCmd::Next)
        } else if has(&ws, &["onceki", "previous", "prev", "geri"]) {
            Some(MediaCmd::Previous)
        } else if has(&ws, &["durdur", "duraklat", "pause", "stop", "kes"]) {
            Some(MediaCmd::Pause)
        } else if has(&ws, &["cal", "devam", "oynat", "play", "resume", "baslat"]) {
            Some(MediaCmd::Play)
        } else {
            None
        };
        if let Some(action) = action {
            return Resolution::Intent(Intent::Media { action });
        }
    }
    // ── Phase 13: start an application (registered apps only), optionally in a project ──
    let open_verb = has(&ws, &["baslat", "calistir", "start", "launch", "run"])
        || ws.iter().any(|w| {
            [
                "ac",
                "acin",
                "acar",
                "acsana",
                "acabilir",
                "acabilirmisin",
                "open",
            ]
            .contains(w)
        });
    if open_verb {
        let app = match_entity(&f, cat.apps);
        let app = match app {
            // aliases of one app are not an ambiguity
            EntityMatch::Ambiguous(c) if c.iter().all(|x| x.id == c[0].id) => {
                EntityMatch::One(c[0].id.clone())
            }
            other => other,
        };
        let proj_named = match_entity(&f, cat.projects);
        let proj_word = has(&ws, &["proje", "project", "repo"]);
        match app {
            EntityMatch::One(app) => {
                let project = match proj_named {
                    EntityMatch::One(p) => Some(p),
                    EntityMatch::Ambiguous(c) => return need("launchApp", "project", c),
                    // "projemde Claude'u başlat": the project selected in the UI; never a silent guess
                    EntityMatch::None if proj_word => match cat.context_project {
                        Some(p) => Some(p.to_owned()),
                        None => {
                            return need(
                                "launchApp",
                                "project",
                                cat.projects.iter().take(8).cloned().collect(),
                            );
                        }
                    },
                    EntityMatch::None => None,
                };
                return Resolution::Intent(Intent::LaunchApp { app, project });
            }
            EntityMatch::Ambiguous(c) => {
                let mut seen: Vec<Named> = Vec::new();
                for x in c {
                    if !seen.iter().any(|y| y.id == x.id) {
                        seen.push(x);
                    }
                }
                return need("launchApp", "app", seen);
            }
            EntityMatch::None
                if proj_word
                    && !has(
                        &ws,
                        &["calisma", "ortam", "workspace", "hazirla", "prepare"],
                    ) =>
            {
                return match proj_named {
                    EntityMatch::One(p) => Resolution::Intent(Intent::OpenProject { project: p }),
                    EntityMatch::Ambiguous(c) => need("openProject", "project", c),
                    EntityMatch::None => match cat.context_project {
                        Some(p) => Resolution::Intent(Intent::OpenProject {
                            project: p.to_owned(),
                        }),
                        None => need(
                            "openProject",
                            "project",
                            cat.projects.iter().take(8).cloned().collect(),
                        ),
                    },
                };
            }
            EntityMatch::None => {}
        }
    }
    // ── work history / Focus summary ──
    let today = has(&ws, &["bugun", "today"]);
    let week = has(&ws, &["hafta", "week"]);
    let summary = has(&ws, &["ozet", "summar", "gecmis", "history", "ne yaptim"])
        || phrase(
            &f,
            &[
                "what did i do",
                "ne yaptim",
                "neler yaptim",
                "ne kadar calistim",
            ],
        );
    if focus
        && (today
            || has(&ws, &["sure", "time", "ne kadar", "how"])
            || phrase(&f, &["how much", "how long", "ne kadar"]))
        && !week
    {
        return Resolution::Intent(Intent::FocusToday);
    }
    if summary && (today || week || has(&ws, &["calisma", "work"])) {
        return Resolution::Intent(Intent::WorkSummary {
            range: if week { Range::Week } else { Range::Today },
        });
    }
    // ── a new automation from a template (Phase 20A) ──
    if has(&ws, &["otomasyon", "automation", "workflow", "akis"])
        && has(
            &ws,
            &[
                "olustur", "create", "kur", "hazirla", "taslak", "draft", "yeni", "new",
            ],
        )
        && !has(
            &ws,
            &["calistir", "run", "onizle", "preview", "sil", "delete"],
        )
    {
        let hits: Vec<_> = TEMPLATE_WORDS
            .iter()
            .filter(|(_, _, _, w)| has(&ws, w))
            .collect();
        if let [one] = hits[..] {
            return Resolution::Intent(Intent::AutomationDraft { template: one.0 });
        }
        let tr = has(&ws, &["otomasyon", "akis"]);
        return need(
            "automationDraft",
            "template",
            TEMPLATE_WORDS
                .iter()
                .map(|(id, t, e, _)| Named {
                    id: (*id).into(),
                    name: if tr { *t } else { *e }.into(),
                })
                .collect(),
        );
    }
    // ── automation preview ──
    if has(&ws, &["otomasyon", "automation", "workflow", "akis"])
        && has(
            &ws,
            &[
                "onizle", "preview", "dene", "dry", "kuru", "calistir", "run", "test",
            ],
        )
    {
        return match match_entity(&f, cat.workflows) {
            EntityMatch::One(id) => Resolution::Intent(Intent::AutomationPreview { workflow: id }),
            EntityMatch::Ambiguous(c) => need("automationPreview", "workflow", c),
            EntityMatch::None => need(
                "automationPreview",
                "workflow",
                cat.workflows.iter().take(8).cloned().collect(),
            ),
        };
    }
    // ── workspace ──
    let ws_word = has(&ws, &["workspace", "calisma alan", "ortam"])
        || phrase(
            &f,
            &[
                "calisma alani",
                "calisma alanini",
                "calisma ortami",
                "calisma ortamini",
            ],
        );
    let prepare = has(
        &ws,
        &[
            "hazirla", "prepare", "ac", "open", "kur", "set", "baslat", "start", "launch",
        ],
    ) || phrase(
        &f,
        &[
            "calismaya baslayalim",
            "calismaya basla",
            "let s work",
            "lets work",
            "start working",
            "work on",
        ],
    );
    if (ws_word && prepare)
        || phrase(
            &f,
            &[
                "calismaya baslayalim",
                "start working on",
                "lets work on",
                "let s work on",
            ],
        )
    {
        if let EntityMatch::One(id) = match_entity(&f, cat.workspaces) {
            return Resolution::Intent(Intent::PrepareWorkspace { workspace: id });
        }
        // a project named: its workspace is resolved by the host (stated project → workspace link)
        return match project() {
            Ok(p) => Resolution::Intent(Intent::PrepareWorkspace {
                workspace: format!("project:{p}"),
            }),
            Err(c) if !c.is_empty() => need("prepareWorkspace", "project", c),
            Err(_) => need(
                "prepareWorkspace",
                "workspace",
                cat.workspaces.iter().take(8).cloned().collect(),
            ),
        };
    }
    // ── projects ──
    let git = has(
        &ws,
        &["git", "branch", "dal", "commit", "degisiklik", "changes"],
    );
    let runtime = has(
        &ws,
        &["surec", "process", "calisan", "running", "port", "runtime"],
    );
    let proj_word = has(&ws, &["proje", "project", "repo"]);
    if git
        && (proj_word
            || !matches!(match_entity(&f, cat.projects), EntityMatch::None)
            || cat.context_project.is_some())
    {
        return match project() {
            Ok(p) => Resolution::Intent(Intent::ProjectGit { project: p }),
            Err(c) => need(
                "projectGit",
                "project",
                if c.is_empty() {
                    cat.projects.iter().take(8).cloned().collect()
                } else {
                    c
                },
            ),
        };
    }
    if runtime && (proj_word || !matches!(match_entity(&f, cat.projects), EntityMatch::None)) {
        return match project() {
            Ok(p) => Resolution::Intent(Intent::ProjectRuntime { project: p }),
            Err(c) => need(
                "projectRuntime",
                "project",
                if c.is_empty() {
                    cat.projects.iter().take(8).cloned().collect()
                } else {
                    c
                },
            ),
        };
    }
    // ── knowledge ──
    let doc = has(
        &ws,
        &[
            "belge",
            "dokuman",
            "doküman",
            "document",
            "doc",
            "not",
            "note",
            "knowledge",
            "bilgi",
        ],
    );
    let search = has(
        &ws,
        &[
            "ara", "bul", "search", "find", "goster", "show", "listele", "list", "hakkinda",
            "about",
        ],
    );
    if doc && search {
        let stop: &[&str] = &[
            "belge",
            "belgeler",
            "belgelerde",
            "belgelerimde",
            "dokuman",
            "dokumanlarda",
            "document",
            "documents",
            "docs",
            "doc",
            "not",
            "notlar",
            "notlarda",
            "notes",
            "note",
            "knowledge",
            "bilgi",
            "bilgilerde",
            "ara",
            "arar",
            "misin",
            "mi",
            "bul",
            "search",
            "find",
            "goster",
            "show",
            "listele",
            "list",
            "in",
            "my",
            "the",
            "for",
            "icin",
            "ile",
            "ilgili",
            "hakkinda",
            "about",
            "bana",
            "me",
            "please",
            "lutfen",
            "de",
            "da",
            "neler",
            "var",
            "what",
            "is",
            "are",
            "a",
            "an",
            "of",
            "to",
        ];
        let q: Vec<&str> = ws.iter().copied().filter(|w| !stop.contains(w)).collect();
        if q.is_empty() {
            return need("knowledgeSearch", "query", vec![]);
        }
        let query: String = q.join(" ").chars().take(200).collect();
        return Resolution::Intent(Intent::KnowledgeSearch { query });
    }
    // ── storage ──
    if has(
        &ws,
        &[
            "depolama", "storage", "disk", "yer", "space", "buyuk", "largest", "biggest", "kapla",
        ],
    ) && !has(&ws, &["ram", "bellek", "memory"])
    {
        return Resolution::Intent(Intent::StorageTop);
    }
    // ── AI sessions ──
    if has(&ws, &["ai", "yapay", "claude", "codex", "ollama"])
        && has(
            &ws,
            &[
                "oturum", "session", "calisan", "running", "aktif", "active", "goster", "show",
                "list",
            ],
        )
    {
        return Resolution::Intent(Intent::AiSessions);
    }
    // ── resources ──
    if has(
        &ws,
        &["ram", "bellek", "memory", "cpu", "islemci", "processor"],
    ) {
        return Resolution::Intent(Intent::ResourceUsage);
    }
    if has(
        &ws,
        &[
            "sistem",
            "system",
            "bilgisayar",
            "computer",
            "saglik",
            "health",
        ],
    ) && has(
        &ws,
        &[
            "durum", "status", "nasil", "how", "goster", "show", "ozet", "summary", "saglik",
            "health",
        ],
    ) {
        return Resolution::Intent(Intent::SystemStatus);
    }
    // ── find project ──
    if proj_word
        && (search
            || has(
                &ws,
                &[
                    "hangi",
                    "which",
                    "kayitli",
                    "registered",
                    "projelerim",
                    "projects",
                ],
            ))
    {
        let q = match match_entity(&f, cat.projects) {
            EntityMatch::One(id) => Some(id),
            _ => None,
        };
        return Resolution::Intent(Intent::FindProject { query: q });
    }
    Resolution::Unknown
}

trait OkOrDefault<T> {
    fn ok_or_default(self) -> Result<T, Vec<Named>>;
}
impl<T> OkOrDefault<T> for Option<T> {
    fn ok_or_default(self) -> Result<T, Vec<Named>> {
        self.ok_or_else(Vec::new)
    }
}

/// Suggestion keys shown for an unknown request (examples of what Local Intelligence understands).
pub const SUGGESTIONS: &[&str] = &[
    "asl.sg.system",
    "asl.sg.ram",
    "asl.sg.storage",
    "asl.sg.projects",
    "asl.sg.git",
    "asl.sg.knowledge",
    "asl.sg.focusToday",
    "asl.sg.summary",
    "asl.sg.workspace",
    "asl.sg.ai",
    "asl.sg.launch",
    "asl.sg.volume",
];

/// Phase 15: AI task commands (TR / EN). A task word or a provider + review verb is required; "Claude'u başlat"
/// stays an application launch. The instructions are the user's own words (after a colon when given), shown on
/// the approval card exactly as they will be stored in the draft.
fn ai_task(text: &str, f: &str, ws: &[&str], cat: &Catalog<'_>) -> Option<Resolution> {
    let task_word = ws
        .iter()
        .any(|w| w.starts_with("gorev") || *w == "task" || *w == "tasks");
    let claude = has(ws, &["claude"]);
    let codex = has(ws, &["codex"]);
    let review = has(
        ws,
        &["incele", "review", "denetle", "analiz", "analy", "audit"],
    );
    if !task_word && !((claude || codex) && review) {
        return None;
    }
    if task_word && has(ws, &["iptal", "cancel", "durdur", "stop", "vazgec"]) {
        return Some(Resolution::Intent(Intent::AiTaskCancel));
    }
    let give = has(
        ws,
        &[
            "ver", "give", "assign", "ata", "olustur", "create", "hazirla", "draft", "yaz",
        ],
    );
    if task_word && !(give && (claude || codex)) && !review {
        // "çalışan AI görevlerini göster", "show running AI tasks", "görevler ne durumda"
        return Some(Resolution::Intent(Intent::AiTasks));
    }
    let provider = match (claude, codex) {
        (true, true) => {
            return Some(Resolution::NeedsEntity {
                intent: "aiTaskDraft",
                entity: "provider",
                candidates: vec![
                    Named {
                        id: "claude".into(),
                        name: "Claude Code".into(),
                    },
                    Named {
                        id: "codex".into(),
                        name: "Codex".into(),
                    },
                ],
            });
        }
        (true, false) => "claude",
        (false, true) => "codex",
        (false, false) => return Some(Resolution::Intent(Intent::AiTasks)),
    };
    let project = match match_entity(f, cat.projects) {
        EntityMatch::One(id) => Some(id),
        EntityMatch::Ambiguous(c) => {
            return Some(Resolution::NeedsEntity {
                intent: "aiTaskDraft",
                entity: "project",
                candidates: c,
            });
        }
        // "bu projeyi Codex ile incele": the project selected in the UI (none → a task without a project folder)
        EntityMatch::None => cat.context_project.map(str::to_owned),
    };
    let task_type = if has(ws, &["guvenlik", "security"]) {
        "securityReview"
    } else if has(ws, &["test"]) {
        "testing"
    } else if has(ws, &["dokuman", "belge", "readme", "documentation", "docs"]) {
        "documentation"
    } else if has(ws, &["arastir", "research"]) {
        "research"
    } else if review {
        "codeReview"
    } else {
        "general"
    };
    let instructions = text
        .split_once(':')
        .map(|(_, rest)| rest.trim())
        .filter(|r| !r.is_empty())
        .unwrap_or(text.trim())
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(4000)
        .collect::<String>();
    Some(Resolution::Intent(Intent::AiTaskDraft {
        provider,
        project,
        task_type,
        instructions,
    }))
}
