//! Local Intelligence: deterministic Turkish / English intent matching over a closed intent set. There is no model
//! here and it never pretends to be one. A request that does not match exactly one intent is **not** guessed: the
//! user gets suggestions. Entities (project / workspace / workflow) are matched against the user's own registered
//! names; an ambiguous name asks instead of picking.
use crate::host::Named;
use crate::tools::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    SystemStatus,
    ResourceUsage,
    StorageTop,
    FindProject { query: Option<String> },
    ProjectGit { project: String },
    ProjectRuntime { project: String },
    KnowledgeSearch { query: String },
    AiSessions,
    FocusToday,
    WorkSummary { range: Range },
    PrepareWorkspace { workspace: String },
    AutomationPreview { workflow: String },
    FocusStart { minutes: Option<u32> },
    FocusPause,
    FocusResume,
    FocusStop,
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
        if n.chars().count() < 2 {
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
    /// project selected as context in the UI (used when the text names none)
    pub context_project: Option<&'a str>,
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
];
