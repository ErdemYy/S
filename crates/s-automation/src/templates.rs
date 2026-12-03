//! Starter workflows built only from real, supported nodes. They are created **disabled** and never pick a real
//! project, workspace, app or document on their own: targets stay empty (validation says `needTarget`) until the
//! user chooses them in the editor.
use crate::model::*;
use crate::validate::{max_risk, trigger_of};

pub const IDS: [&str; 6] = [
    "developmentStart",
    "memoryWatch",
    "aiSessionCompleted",
    "studySession",
    "storageCheck",
    "projectKnowledge",
];

fn n(id: &str, x: f64, y: f64, spec: Spec) -> Node {
    Node {
        id: id.into(),
        x,
        y,
        spec,
    }
}
fn e(from: &str, to: &str, port: Port) -> Edge {
    Edge {
        id: format!("{from}-{to}"),
        from: from.into(),
        to: to.into(),
        port,
    }
}

fn tr(lang: &str, tr: &str, en: &str) -> String {
    if lang == "tr" { tr } else { en }.to_owned()
}

/// (name, description, graph, policy) of a template in `lang` (`tr` | `en`).
pub fn build(id: &str, lang: &str) -> Option<(String, String, Graph, Policy)> {
    use Port::*;
    use Spec::*;
    let x = |i: u32| 80.0 + 220.0 * i as f64;
    let (name, desc, nodes, edges, policy) = match id {
        "developmentStart" => (
            tr(lang, "Geliştirme Başlangıcı", "Development Start"),
            tr(
                lang,
                "Kayıtlı projeyi açar, workspace planını hazırlar; onayınızla etkinleştirir ve isteğe bağlı Focus başlatır.",
                "Opens a registered project, prepares the workspace plan, activates it after your approval and optionally starts Focus.",
            ),
            vec![
                n("trigger", x(0), 160.0, Manual),
                n(
                    "project",
                    x(1),
                    160.0,
                    OpenProject {
                        project_id: String::new(),
                    },
                ),
                n(
                    "plan",
                    x(2),
                    160.0,
                    WorkspacePrepare {
                        workspace_id: String::new(),
                    },
                ),
                n(
                    "apply",
                    x(3),
                    160.0,
                    WorkspaceApply {
                        workspace_id: String::new(),
                    },
                ),
                n(
                    "focus",
                    x(4),
                    160.0,
                    FocusStart {
                        preset: FocusPreset::P50,
                    },
                ),
                n("done", x(5), 160.0, Success),
            ],
            vec![
                e("trigger", "project", Next),
                e("project", "plan", Next),
                e("plan", "apply", Next),
                e("apply", "focus", Next),
                e("focus", "done", Next),
            ],
            Policy {
                cooldown_s: 0,
                timeout_s: 900,
            },
        ),
        "memoryWatch" => (
            tr(lang, "Bellek İzleme", "Memory Watch"),
            tr(
                lang,
                "Bellek kullanımı 5 dakika boyunca eşiğin üstünde kalırsa yeniden doğrular, özet çıkarır ve S bildirimi gösterir. Hiçbir işlemi kapatmaz.",
                "When memory stays above the threshold for 5 minutes it re-checks, summarises and shows an S notification. Never ends a process.",
            ),
            vec![
                n(
                    "trigger",
                    x(0),
                    160.0,
                    MemoryHigh {
                        pct: 85,
                        minutes: 5,
                    },
                ),
                n(
                    "check",
                    x(1),
                    160.0,
                    Condition {
                        expr: Expr::Test {
                            field: Field::MemoryUsedPct,
                            cmp: Cmp::Gt { value: 85.0 },
                            subject: None,
                        },
                        wait_s: 0,
                        on_unknown: OnUnknown::Skip,
                    },
                ),
                n("summary", x(2), 160.0, SystemSummary),
                n("end", x(3), 160.0, End),
            ],
            vec![
                e("trigger", "check", Next),
                e("check", "summary", True),
                e("summary", "end", Next),
            ],
            Policy {
                cooldown_s: 1800,
                timeout_s: 120,
            },
        ),
        "aiSessionCompleted" => (
            tr(lang, "AI Oturumu Tamamlandı", "AI Session Completed"),
            tr(
                lang,
                "Doğrulanmış bir AI tamamlanma olayında ilgili projeyle birlikte bildirim gösterir ve aktivite kaydı oluşturur. AI aracına hiçbir şey göndermez.",
                "On a verified AI completion event shows a notification with the related project and records an activity. Never sends anything to the AI tool.",
            ),
            vec![
                n(
                    "trigger",
                    x(0),
                    160.0,
                    AiEvent {
                        event: AiEventKind::Completed,
                        provider: None,
                    },
                ),
                n(
                    "notify",
                    x(1),
                    160.0,
                    Notify {
                        text: tr(lang, "AI oturumu tamamlandı", "AI session completed"),
                    },
                ),
                n(
                    "log",
                    x(2),
                    160.0,
                    ActivityLog {
                        text: tr(lang, "AI oturumu tamamlandı", "AI session completed"),
                    },
                ),
                n("end", x(3), 160.0, End),
            ],
            vec![
                e("trigger", "notify", Next),
                e("notify", "log", Next),
                e("log", "end", Next),
            ],
            Policy {
                cooldown_s: 60,
                timeout_s: 60,
            },
        ),
        "studySession" => (
            tr(lang, "Çalışma Oturumu", "Study Session"),
            tr(
                lang,
                "Belirlediğiniz saatte onay ister; onaylarsanız Study workspace'ini etkinleştirir ve Focus başlatır.",
                "At the time you choose it asks for approval; if you approve it activates the Study workspace and starts Focus.",
            ),
            vec![
                n(
                    "trigger",
                    x(0),
                    160.0,
                    Schedule {
                        at: "19:00".into(),
                        days: Days::Weekdays,
                        date: None,
                    },
                ),
                n("approve", x(1), 160.0, Approval),
                n(
                    "apply",
                    x(2),
                    160.0,
                    WorkspaceApply {
                        workspace_id: String::new(),
                    },
                ),
                n(
                    "focus",
                    x(3),
                    160.0,
                    FocusStart {
                        preset: FocusPreset::P25,
                    },
                ),
                n("done", x(4), 160.0, Success),
            ],
            vec![
                e("trigger", "approve", Next),
                e("approve", "apply", Next),
                e("apply", "focus", Next),
                e("focus", "done", Next),
            ],
            Policy {
                cooldown_s: 3600,
                timeout_s: 900,
            },
        ),
        "storageCheck" => (
            tr(lang, "Depolama Kontrolü", "Storage Check"),
            tr(
                lang,
                "Boş alan düşünce salt okunur depolama özetini bildirir ve Storage ekranını açar. Temizlik veya silme yapmaz.",
                "When free space runs low it reports a read-only storage summary and opens the Storage screen. No cleanup, no deletion.",
            ),
            vec![
                n("trigger", x(0), 160.0, DiskLow { free_pct: 10 }),
                n("summary", x(1), 160.0, StorageSummary),
                n(
                    "screen",
                    x(2),
                    160.0,
                    OpenScreen {
                        screen: Screen::Storage,
                    },
                ),
                n("end", x(3), 160.0, End),
            ],
            vec![
                e("trigger", "summary", Next),
                e("summary", "screen", Next),
                e("screen", "end", Next),
            ],
            Policy {
                cooldown_s: 21_600,
                timeout_s: 60,
            },
        ),
        "projectKnowledge" => (
            tr(lang, "Proje Bilgisi", "Project Knowledge"),
            tr(
                lang,
                "Kayıtlı projeyi açar ve Knowledge görünümüne geçer. Yetkilendirilmiş bir belgeyi açmak için düğüm ekleyebilirsiniz.",
                "Opens a registered project and switches to Knowledge. You can add a node that opens an authorised document.",
            ),
            vec![
                n("trigger", x(0), 160.0, Manual),
                n(
                    "project",
                    x(1),
                    160.0,
                    OpenProject {
                        project_id: String::new(),
                    },
                ),
                n(
                    "knowledge",
                    x(2),
                    160.0,
                    OpenScreen {
                        screen: Screen::Knowledge,
                    },
                ),
                n("end", x(3), 160.0, End),
            ],
            vec![
                e("trigger", "project", Next),
                e("project", "knowledge", Next),
                e("knowledge", "end", Next),
            ],
            Policy {
                cooldown_s: 0,
                timeout_s: 120,
            },
        ),
        _ => return None,
    };
    Some((name, desc, Graph { nodes, edges }, policy))
}

pub fn list() -> Vec<TemplateInfo> {
    IDS.iter()
        .filter_map(|id| {
            let (_, _, g, _) = build(id, "en")?;
            let mut needs: Vec<String> = vec![];
            for nd in &g.nodes {
                let k = match &nd.spec {
                    Spec::OpenProject { project_id } if project_id.is_empty() => "au.need.project",
                    Spec::WorkspacePrepare { workspace_id }
                    | Spec::WorkspaceApply { workspace_id }
                        if workspace_id.is_empty() =>
                    {
                        "au.need.workspace"
                    }
                    _ => continue,
                };
                if !needs.iter().any(|x| x == k) {
                    needs.push(k.into());
                }
            }
            Some(TemplateInfo {
                id: (*id).into(),
                trigger: trigger_of(&g)
                    .map(|t| t.spec.type_id().into())
                    .unwrap_or_default(),
                nodes: g.nodes.len() as u32,
                max_risk: max_risk(&g),
                needs,
            })
        })
        .collect()
}
