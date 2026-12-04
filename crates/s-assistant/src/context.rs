//! Context Intelligence: only what the user selected (project, documents, source kinds) is read, each item is
//! bounded, the total is bounded, and every item is shown in the UI with whether it was sent. Reading a source
//! (local) and sending it to an **external** provider are two separate permissions: an item whose kind is not
//! allowed by the sharing policy is withheld from an external model even though the user selected it.
use crate::host::{AssistantHost, ToolData};
use crate::model::{ContextInput, ContextItemView, ContextKind, SharePolicy, SourceRef};
use crate::privacy::{bound, redact_secrets, untrusted};
use crate::tools::{Range, ToolCall};

pub const MAX_DOCS: usize = 5;
pub const MAX_ITEM_CHARS: usize = 6000;

pub struct Built {
    /// text block for the model (empty when nothing may be sent)
    pub text: String,
    pub items: Vec<ContextItemView>,
    pub sources: Vec<SourceRef>,
    pub untrusted: bool,
}

/// Which read tool provides a selected context kind.
fn call_for(kind: ContextKind, project: Option<&str>, query: &str) -> Option<ToolCall> {
    Some(match kind {
        ContextKind::System => ToolCall::GetSystemSummary,
        ContextKind::Activity => ToolCall::GetActivitySummary {
            range: Range::Today,
        },
        ContextKind::Workspaces => ToolCall::GetWorkspaceSummary { workspace_id: None },
        ContextKind::Ai => ToolCall::GetAiSessions,
        ContextKind::Storage => ToolCall::GetStorageSummary,
        ContextKind::Automation => ToolCall::GetAutomationSummary,
        ContextKind::Projects => ToolCall::GetProjectSummary {
            project_id: project?.to_owned(),
        },
        ContextKind::Knowledge => ToolCall::SearchKnowledge {
            query: query.chars().take(200).collect(),
            project_id: project.map(str::to_owned),
        },
    })
}

pub fn label(kind: ContextKind) -> &'static str {
    match kind {
        ContextKind::System => "asl.ctx.system",
        ContextKind::Projects => "asl.ctx.project",
        ContextKind::Knowledge => "asl.ctx.knowledge",
        ContextKind::Activity => "asl.ctx.activity",
        ContextKind::Ai => "asl.ctx.ai",
        ContextKind::Storage => "asl.ctx.storage",
        ContextKind::Automation => "asl.ctx.automation",
        ContextKind::Workspaces => "asl.ctx.workspaces",
    }
}

/// Serialize a tool result for a model: compact JSON, secrets redacted, bounded, third-party text wrapped.
pub fn for_model(name: &str, d: &ToolData, max: usize) -> String {
    let json = redact_secrets(&d.value.to_string());
    let body = bound(&json, max);
    if d.untrusted {
        untrusted(name, &body)
    } else {
        body
    }
}

pub fn build(
    host: &dyn AssistantHost,
    input: &ContextInput,
    query: &str,
    external: bool,
    share: &SharePolicy,
    budget: usize,
) -> Built {
    let mut kinds: Vec<ContextKind> = input.kinds.clone();
    if input.project_id.is_some() && !kinds.contains(&ContextKind::Projects) {
        kinds.insert(0, ContextKind::Projects);
    }
    kinds.sort();
    kinds.dedup();
    let mut reads: Vec<(ContextKind, String, ToolCall)> = vec![];
    for k in kinds {
        if let Some(c) = call_for(k, input.project_id.as_deref(), query) {
            reads.push((k, label(k).to_owned(), c));
        }
    }
    for d in input.documents.iter().take(MAX_DOCS) {
        reads.push((
            ContextKind::Knowledge,
            "asl.ctx.document".to_owned(),
            ToolCall::GetAuthorizedDocumentExcerpt {
                doc_id: *d,
                query: Some(query.chars().take(200).collect()),
            },
        ));
    }
    let mut out = Built {
        text: String::new(),
        items: vec![],
        sources: vec![],
        untrusted: false,
    };
    let mut used = 0usize;
    for (kind, label, call) in reads {
        let Ok(d) = host.read(&call) else {
            continue;
        };
        let withheld = external && !kind.shared(share);
        let left = budget.saturating_sub(used);
        let piece = for_model(call.spec().name, &d, MAX_ITEM_CHARS.min(left));
        let sent = !withheld && left > 64;
        let title = d
            .sources
            .first()
            .filter(|_| matches!(call, ToolCall::GetAuthorizedDocumentExcerpt { .. }))
            .map(|s| s.title.clone())
            .unwrap_or(label);
        out.items.push(ContextItemView {
            kind,
            label: title,
            chars: piece.chars().count() as u32,
            sent,
            withheld,
        });
        out.sources.extend(d.sources.iter().cloned());
        if sent {
            used += piece.chars().count();
            out.untrusted |= d.untrusted;
            out.text
                .push_str(&format!("## {}\n{}\n\n", call.spec().name, piece));
        }
    }
    out.sources
        .dedup_by(|a, b| a.kind == b.kind && a.id == b.id);
    out
}
