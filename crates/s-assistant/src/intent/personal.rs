//! Phase 18 (ADR-0028): Personal Intelligence commands (TR / EN). Matched before every other intent, and only on
//! explicit wording — "remember", "forget", "what do you know about me", "where did I leave off", the daily
//! briefing. Nothing is inferred from a casual sentence. The memory text is the user's own words, shown on the
//! approval card exactly as it will be stored; the shell refuses credentials and sensitive classes.
use super::{Catalog, EntityMatch, Intent, Resolution, has, match_entity, phrase};
use crate::host::Named;
use crate::tools::Range;

/// Closed category keys (mirrors `s_intelligence::model::Category::key`).
pub const MEMORY_CATEGORIES: [&str; 11] = [
    "preference",
    "projectDecision",
    "convention",
    "routine",
    "learningGoal",
    "fact",
    "assistantPreference",
    "technology",
    "milestone",
    "nextStep",
    "note",
];

const RECALL: &[&str] = &[
    "hakkimda ne biliyorsun",
    "hakkimda neler biliyorsun",
    "hakkimda ne hatirliyorsun",
    "hakkimda neler hatirliyorsun",
    "benim hakkimda ne biliyorsun",
    "what do you know about me",
    "what do you remember about me",
    "tercihlerim neler",
    "tercihlerimi goster",
    "tercihlerimi listele",
    "what are my preferences",
    "show my preferences",
    "neleri hatirliyorsun",
    "ne hatirliyorsun",
    "what do you remember",
    "proje hafizasini goster",
    "proje hafizasi",
    "show project memory",
    "project memory",
];

const BRIEFING: &[&str] = &[
    "bugun ne yapmaliyim",
    "bugun neler yapmaliyim",
    "bugunku planim",
    "bugunku plan",
    "bugun planim ne",
    "gunluk ozet",
    "gunluk brifing",
    "gunun ozeti",
    "what should i do today",
    "daily briefing",
    "my daily briefing",
    "plan for today",
    "my plan for today",
    "todays plan",
];

const CONTINUITY: &[&str] = &[
    "nerede kalmistim",
    "nerede kaldim",
    "en son nerede kalmistim",
    "kaldigim yer",
    "kaldigim yerden",
    "where did i leave off",
    "where was i",
    "devam plani",
    "devam planini",
    "resume plan",
    "acik isler",
    "acik isleri",
    "acik gorevler",
    "open items",
    "open tasks",
];

fn project_of(f: &str, cat: &Catalog<'_>) -> Result<Option<String>, Vec<Named>> {
    match match_entity(f, cat.projects) {
        EntityMatch::One(id) => Ok(Some(id)),
        EntityMatch::Ambiguous(c) => Err(c),
        EntityMatch::None => {
            if phrase(
                f,
                &[
                    "bu proje",
                    "bu projede",
                    "bu projenin",
                    "bu proje icin",
                    "this project",
                    "in this project",
                    "for this project",
                ],
            ) {
                Ok(cat.context_project.map(str::to_owned))
            } else {
                Ok(None)
            }
        }
    }
}

fn need(intent: &'static str, entity: &'static str, c: Vec<Named>) -> Resolution {
    Resolution::NeedsEntity {
        intent,
        entity,
        candidates: c,
    }
}

/// The user's words after the command: after the first ':' when given, else the sentence without the marker words.
fn content(text: &str, markers: &[&str]) -> String {
    if let Some((_, after)) = text.split_once(':')
        && !after.trim().is_empty()
    {
        return after.trim().chars().take(1000).collect();
    }
    let out: Vec<&str> = text
        .split_whitespace()
        .filter(|w| {
            let f = super::fold(w);
            !markers.contains(&f.as_str())
        })
        .collect();
    out.join(" ")
        .trim_matches(|c: char| c == ',' || c == '.' || c.is_whitespace())
        .chars()
        .take(1000)
        .collect()
}

pub(super) fn resolve(text: &str, f: &str, ws: &[&str], cat: &Catalog<'_>) -> Option<Resolution> {
    // ── recall (before "remember": "ne hatırlıyorsun" is a question) ──
    let recall_q = phrase(f, RECALL)
        || (has(ws, &["hatirliyor", "hatirladik", "biliyorsun", "remember"])
            && has(ws, &["proje", "project"])
            && has(ws, &["ne", "neler", "what", "goster", "show"]));
    if recall_q {
        let about_me = phrase(
            f,
            &[
                "hakkimda",
                "about me",
                "tercihlerim",
                "tercihlerimi",
                "my preferences",
            ],
        );
        return Some(match project_of(f, cat) {
            Err(c) => need("recallMemories", "project", c),
            Ok(project) => {
                if project.is_none() && !about_me && has(ws, &["proje", "project"]) {
                    // "proje hafızasını göster" without a project → ask which one
                    return Some(need(
                        "recallMemories",
                        "project",
                        cat.projects.iter().take(8).cloned().collect(),
                    ));
                }
                Resolution::Intent(Intent::RecallMemories { project, about_me })
            }
        });
    }
    // ── remember ──
    let assistant_pref = f.contains("yapmani istiyorum")
        || f.contains("vermeni istiyorum")
        || ((phrase(f, &["bundan sonra", "from now on", "her zaman", "always"]))
            && has(
                ws,
                &[
                    "istiyorum",
                    "want",
                    "cevap",
                    "yanit",
                    "answer",
                    "respond",
                    "reply",
                    "acikla",
                    "explain",
                    "yaz",
                    "write",
                ],
            ));
    let remember = ws
        .iter()
        .any(|w| ["hatirla", "unutma", "remember", "aklinda"].contains(w))
        && !f.starts_with("do you remember")
        || phrase(
            f,
            &[
                "kaydet hafizana",
                "hafizana kaydet",
                "hafizana al",
                "save to memory",
                "note that",
                "keep in mind",
            ],
        );
    if remember || assistant_pref {
        let words = [
            "sunu", "bunu", "hatirla", "unutma", "lutfen", "please", "remember", "that", "aklinda",
            "tut", "hafizana", "kaydet", "al", "save", "to", "memory", "keep", "in", "mind",
            "note",
        ];
        let c = if remember {
            content(text, &words)
        } else {
            text.trim().chars().take(1000).collect()
        };
        if c.chars().count() < 3 {
            return Some(need("rememberMemory", "content", vec![]));
        }
        let project = match project_of(f, cat) {
            Ok(p) => p,
            Err(c) => return Some(need("rememberMemory", "project", c)),
        };
        let category = if assistant_pref {
            "assistantPreference"
        } else if project.is_some()
            && has(
                ws,
                &["karar", "decid", "kullanacag", "will", "secti", "chose"],
            )
        {
            "projectDecision"
        } else if has(ws, &["sonraki", "next"]) && has(ws, &["adim", "step"]) {
            "nextStep"
        } else if has(ws, &["ogren", "learn"]) {
            "learningGoal"
        } else if has(ws, &["tercih", "prefer", "severim", "like"]) {
            "preference"
        } else if has(ws, &["kural", "convention", "standart", "standard"]) {
            "convention"
        } else {
            "fact"
        };
        if category == "projectDecision" && project.is_none() {
            return Some(need(
                "rememberMemory",
                "project",
                cat.projects.iter().take(8).cloned().collect(),
            ));
        }
        return Some(Resolution::Intent(Intent::RememberMemory {
            content: c,
            category,
            project,
        }));
    }
    // ── forget ──
    if ws.iter().any(|w| ["unut", "forget"].contains(w)) {
        let stop = [
            "unut",
            "forget",
            "bunu",
            "sunu",
            "lutfen",
            "please",
            "about",
            "the",
            "my",
            "hakkindaki",
            "ile",
            "ilgili",
            "hatirladigin",
            "that",
            "memory",
            "hafizadan",
            "hafizandan",
        ];
        let q: Vec<&str> = ws.iter().copied().filter(|w| !stop.contains(w)).collect();
        if q.is_empty() {
            return Some(need("forgetMemory", "memory", vec![]));
        }
        return Some(Resolution::Intent(Intent::ForgetMemory {
            query: q.join(" ").chars().take(200).collect(),
        }));
    }
    // ── update → Memory Studio (an edit is made where the user sees the whole record) ──
    if has(ws, &["guncelle", "update", "duzelt", "degistir", "edit"])
        && has(ws, &["hafiza", "memory", "tercih", "preference", "hatira"])
    {
        let stop = [
            "guncelle",
            "update",
            "duzelt",
            "degistir",
            "edit",
            "hafizadaki",
            "hafiza",
            "memory",
            "the",
            "my",
            "bu",
            "su",
        ];
        let q: Vec<&str> = ws.iter().copied().filter(|w| !stop.contains(w)).collect();
        return Some(Resolution::Intent(Intent::UpdateMemory {
            query: (!q.is_empty()).then(|| q.join(" ").chars().take(200).collect()),
        }));
    }
    // ── daily briefing ──
    if phrase(f, BRIEFING) {
        return Some(Resolution::Intent(Intent::PersonalBriefing));
    }
    // ── project continuity ──
    if phrase(f, CONTINUITY) {
        return Some(match project_of(f, cat) {
            Ok(project) => Resolution::Intent(Intent::ProjectContinuity { project }),
            Err(c) => need("projectContinuity", "project", c),
        });
    }
    // ── which projects this week (measured Focus time per project) ──
    if has(ws, &["hangi", "which"])
        && has(ws, &["proje", "project"])
        && has(ws, &["hafta", "week", "bugun", "today"])
        && has(ws, &["calis", "work", "odak", "focus"])
    {
        let range = if has(ws, &["hafta", "week"]) {
            Range::Week
        } else {
            Range::Today
        };
        return Some(Resolution::Intent(Intent::PersonalAnalytics { range }));
    }
    None
}
