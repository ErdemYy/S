//! Reports. Two kinds, never mixed up:
//! - **Deterministic**: built by S from the quotes it extracted; no sentence is written by a model and the report says so.
//! - **Model synthesis**: the model's lines, each claim's citations checked by S against this research's sources
//!   (unknown ids removed and listed, quotes searched in the cited source's kept text, unread sources flagged).
//!
//! Exports escape everything: Markdown and text are plain, HTML is S's own fixed template with every value escaped.
use crate::limits;
use crate::model::{
    Access, Cite, CiteStatus, Claim, ClaimKind, ExportFormat, Mark, Report, Session, Source, Stage,
    Synthesis,
};

pub fn now() -> f64 {
    crate::now_ms() as f64
}

fn t<'a>(lang: &str, tr: &'a str, en: &'a str) -> &'a str {
    if lang == "tr" { tr } else { en }
}

/// Built only from what S extracted. The summary says that plainly.
pub fn deterministic(s: &Session) -> Report {
    let lang = s.plan.lang.as_str();
    let used: Vec<&Source> = s
        .sources
        .iter()
        .filter(|x| x.mark != Some(Mark::Excluded))
        .collect();
    let read = used.iter().filter(|x| x.access.read()).count();
    let mut claims = Vec::new();
    for src in used.iter().filter(|x| x.access.read()) {
        for e in s.evidence.iter().filter(|e| e.source_id == src.id).take(2) {
            if claims.len() >= limits::CLAIMS {
                break;
            }
            claims.push(Claim {
                kind: ClaimKind::Finding,
                text: format!("“{}”", e.quote),
                cites: vec![Cite {
                    source_id: src.id.clone(),
                    evidence_id: Some(e.id.clone()),
                    status: CiteStatus::Verified,
                }],
                unknown_cites: Vec::new(),
            });
        }
    }
    let mut limitations = Vec::new();
    let partial = matches!(s.stage, Stage::Partial | Stage::Cancelled | Stage::Failed);
    if partial {
        limitations.push(
            t(
                lang,
                "Araştırma tamamlanmadı; rapor kısmi sonuçlara dayanıyor.",
                "The research did not finish; the report rests on partial results.",
            )
            .to_owned(),
        );
    }
    let unread = used.len() - read;
    if unread > 0 {
        limitations.push(format!(
            "{} {unread}",
            t(
                lang,
                "Açılmadan yalnız arama sonucu veya metaveri olarak listelenen kaynak:",
                "Sources listed only as a search result or metadata, not opened:"
            )
        ));
    }
    let dynamic = used.iter().filter(|x| x.access == Access::Dynamic).count();
    if dynamic > 0 {
        limitations.push(format!(
            "{} {dynamic}",
            t(
                lang,
                "JavaScript gerektirdiği için metni alınamayan sayfa:",
                "Pages whose text needs JavaScript and could not be read:"
            )
        ));
    }
    let failed = used
        .iter()
        .filter(|x| {
            matches!(
                x.access,
                Access::Failed | Access::Blocked | Access::Restricted | Access::Skipped
            )
        })
        .count();
    if failed > 0 {
        limitations.push(format!(
            "{} {failed}",
            t(
                lang,
                "Açılamayan, engellenen veya bütçe nedeniyle atlanan kaynak:",
                "Sources that failed, were blocked or skipped for the budget:"
            )
        ));
    }
    limitations.push(
        t(
            lang,
            "Bu rapor yapay zekâ sentezi içermez: alıntılar kaynaklardan aynen alındı; çelişki analizi yapılmadı.",
            "This report contains no model synthesis: quotes are copied verbatim from the sources; no contradiction analysis was made.",
        )
        .to_owned(),
    );
    let open_questions: Vec<String> = s
        .plan
        .subtopics
        .iter()
        .filter(|sub| {
            let terms = crate::quality::terms(sub, &[]);
            !s.evidence
                .iter()
                .any(|e| crate::quality::matched(&e.quote, &terms) > 0)
        })
        .map(|sub| {
            format!(
                "{} {sub}",
                t(
                    lang,
                    "Alıntılarda karşılığı bulunamayan alt konu:",
                    "Sub-topic without a matching quote:"
                )
            )
        })
        .collect();
    Report {
        title: s.plan.question.clone(),
        question: s.plan.question.clone(),
        scope: scope(s),
        summary: format!(
            "{} {} / {}",
            t(
                lang,
                "Deterministik kaynak özeti — okunan / listelenen kaynak:",
                "Deterministic source summary — sources read / listed:"
            ),
            read,
            used.len()
        ),
        claims,
        limitations,
        open_questions,
        conclusion: String::new(),
        references: used.iter().map(|x| x.id.clone()).collect(),
        synthesis: Synthesis::Deterministic,
        partial,
        edited: false,
        updated_at: now(),
    }
}

fn scope(s: &Session) -> String {
    let p = &s.plan;
    let mut v = vec![format!("{:?}", p.mode).to_lowercase()];
    if !p.subtopics.is_empty() {
        v.push(p.subtopics.join("; "));
    }
    if !p.providers.is_empty() {
        v.push(
            p.providers
                .iter()
                .map(|x| x.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    v.join(" · ")
}

/// `[S1]`, `[S1][S2]`, `[S1, S2]` → ids, and the text with the markers removed.
pub fn cites_in(text: &str) -> (Vec<String>, String) {
    let mut ids = Vec::new();
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('[') {
        clean.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find(']') {
            Some(j) if j <= 40 => {
                let inner = &after[..j];
                let parts: Vec<&str> = inner
                    .split([',', ';', ' '])
                    .filter(|p| !p.is_empty())
                    .collect();
                let all = !parts.is_empty()
                    && parts.iter().all(|p| {
                        p.len() >= 2
                            && p.len() <= 4
                            && p.starts_with('S')
                            && p[1..].bytes().all(|b| b.is_ascii_digit())
                    });
                if all {
                    for p in parts {
                        if !ids.contains(&p.to_owned()) {
                            ids.push(p.to_owned());
                        }
                    }
                } else {
                    clean.push('[');
                    clean.push_str(inner);
                    clean.push(']');
                }
                rest = &after[j + 1..];
            }
            _ => {
                clean.push('[');
                rest = after;
            }
        }
    }
    clean.push_str(rest);
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.replace(" .", ".").replace(" ,", ",");
    (ids, clean)
}

/// Quoted passages (≥ 12 characters) in a claim.
pub fn quotes_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (open, close) in [('"', '"'), ('“', '”'), ('«', '»')] {
        let mut rest = text;
        while let Some(i) = rest.find(open) {
            let after = &rest[i + open.len_utf8()..];
            let Some(j) = after.find(close) else { break };
            let q = after[..j].trim();
            if q.chars().count() >= 12 && out.len() < 8 {
                out.push(q.to_owned());
            }
            rest = &after[j + close.len_utf8()..];
        }
    }
    out
}

fn norm(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['“', '”', '„'], "\"")
        .replace(['‘', '’'], "'")
        .to_lowercase()
}

/// Turn a model answer into checked claims. Unknown source ids are removed from the citations and listed.
pub fn checked_claims(
    answer: &str,
    s: &Session,
    text_of: &dyn Fn(&str) -> Option<String>,
) -> (Vec<Claim>, String, Vec<String>, Vec<String>, String) {
    let mut claims = Vec::new();
    let (mut summary, mut conclusion) = (String::new(), String::new());
    let (mut limitations, mut open) = (Vec::new(), Vec::new());
    let mut last: Option<&'static str> = None;
    let mut buf = String::new();
    let mut flush = |kind: Option<&'static str>, text: &str, claims: &mut Vec<Claim>| {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        match kind {
            Some("SUMMARY") => summary = clip(&cites_in(text).1, 2000),
            Some("CONCLUSION") => conclusion = clip(&cites_in(text).1, 2000),
            Some("LIMITATION") if limitations.len() < 20 => {
                limitations.push(clip(&cites_in(text).1, 600))
            }
            Some("OPEN") if open.len() < 20 => open.push(clip(&cites_in(text).1, 600)),
            Some(k @ ("FINDING" | "CONFLICT")) if claims.len() < limits::CLAIMS => {
                claims.push(claim(
                    if k == "CONFLICT" {
                        ClaimKind::Conflict
                    } else {
                        ClaimKind::Finding
                    },
                    text,
                    s,
                    text_of,
                ));
            }
            _ => {}
        }
    };
    for line in answer.lines().take(400) {
        let l = line.trim().trim_start_matches(['-', '*', '#', ' ']);
        let tag = [
            "SUMMARY",
            "FINDING",
            "CONFLICT",
            "LIMITATION",
            "OPEN",
            "CONCLUSION",
        ]
        .into_iter()
        .find(|k| l.starts_with(&format!("{k}:")));
        match tag {
            Some(k) => {
                flush(last, &buf, &mut claims);
                buf = l[k.len() + 1..].to_owned();
                last = Some(k);
            }
            None if !l.is_empty() => {
                buf.push(' ');
                buf.push_str(l);
            }
            None => {}
        }
    }
    flush(last, &buf, &mut claims);
    (claims, summary, limitations, open, conclusion)
}

fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

pub fn claim(
    kind: ClaimKind,
    raw: &str,
    s: &Session,
    text_of: &dyn Fn(&str) -> Option<String>,
) -> Claim {
    let (ids, text) = cites_in(raw);
    let quotes = quotes_in(&text);
    let mut cites = Vec::new();
    let mut unknown = Vec::new();
    for id in ids.into_iter().take(10) {
        match s.sources.iter().find(|x| x.id == id) {
            None => unknown.push(id),
            Some(src) => {
                let status = if !src.access.read() {
                    CiteStatus::NotRead
                } else if quotes.is_empty() {
                    CiteStatus::SourceRead
                } else {
                    let hay = norm(&text_of(&src.id).unwrap_or_default());
                    let ev = s
                        .evidence
                        .iter()
                        .filter(|e| e.source_id == src.id)
                        .map(|e| norm(&e.quote))
                        .collect::<Vec<_>>()
                        .join(" ");
                    if quotes.iter().all(|q| {
                        let q = norm(q);
                        hay.contains(&q) || ev.contains(&q)
                    }) {
                        CiteStatus::Verified
                    } else {
                        CiteStatus::QuoteNotFound
                    }
                };
                cites.push(Cite {
                    source_id: id,
                    evidence_id: None,
                    status,
                });
            }
        }
    }
    Claim {
        kind,
        text: clip(&text, limits::CLAIM),
        cites,
        unknown_cites: unknown,
    }
}

pub fn from_model(
    s: &Session,
    answer: &str,
    provider: &str,
    model: &str,
    external: bool,
    text_of: &dyn Fn(&str) -> Option<String>,
) -> Report {
    let base = deterministic(s);
    let (claims, summary, mut limitations, open, conclusion) = checked_claims(answer, s, text_of);
    if claims.iter().any(|c| c.cites.is_empty()) {
        limitations.push(
            t(
                &s.plan.lang,
                "Bazı ifadeler hiçbir kaynağa dayandırılmadı; doğrulanmamış kabul edin.",
                "Some statements cite no source; treat them as unverified.",
            )
            .to_owned(),
        );
    }
    if base.partial {
        limitations.insert(0, base.limitations[0].clone());
    }
    Report {
        summary: if summary.is_empty() {
            base.summary
        } else {
            summary
        },
        claims,
        limitations,
        open_questions: open,
        conclusion,
        synthesis: Synthesis::Model {
            provider: provider.to_owned(),
            model: model.to_owned(),
            external,
        },
        ..base
    }
}

// ── exports ──

pub fn esc_html(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            c if c.is_control() && c != '\n' => o.push(' '),
            c => o.push(c),
        }
    }
    o
}

/// Markdown control characters of untrusted text are escaped so a source title cannot inject links or HTML.
pub fn esc_md(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(
            c,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '!' | '(' | ')'
        ) {
            o.push('\\');
        }
        o.push(if c.is_control() { ' ' } else { c });
    }
    o
}

fn cite_label(c: &Cite) -> String {
    let st = match c.status {
        CiteStatus::Verified => "",
        CiteStatus::SourceRead => "",
        CiteStatus::QuoteNotFound => "?",
        CiteStatus::NotRead => "*",
    };
    format!("[{}{st}]", c.source_id)
}

fn ref_line(x: &Source) -> String {
    let mut v = vec![x.title.clone()];
    if !x.authors.is_empty() {
        v.push(
            x.authors
                .iter()
                .take(4)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    if let Some(p) = x.publisher.as_ref().or(x.venue.as_ref()) {
        v.push(p.clone());
    }
    if let Some(d) = x.published.as_ref() {
        v.push(d.clone());
    } else if let Some(y) = x.year {
        v.push(y.to_string());
    }
    if let Some(d) = &x.doi {
        v.push(format!("doi:{d}"));
    }
    v.join(" · ")
}

pub fn export(s: &Session, r: &Report, f: ExportFormat) -> String {
    let lang = s.plan.lang.as_str();
    let src = |id: &str| s.sources.iter().find(|x| x.id == id);
    let synth = match &r.synthesis {
        Synthesis::Deterministic => t(
            lang,
            "Deterministik kaynak özeti (yapay zekâ yok)",
            "Deterministic source summary (no model)",
        )
        .to_owned(),
        Synthesis::Model {
            provider, model, ..
        } => format!(
            "{}: {provider} / {model}",
            t(lang, "Model sentezi", "Model synthesis")
        ),
    };
    let state = if r.partial {
        t(lang, "KISMİ", "PARTIAL")
    } else {
        t(lang, "TAMAMLANDI", "COMPLETED")
    };
    let key = t(
        lang,
        "İşaretler: [Sn?] alıntı kaynakta bulunamadı · [Sn*] kaynak açılmadı",
        "Marks: [Sn?] quote not found in the source · [Sn*] source not opened",
    );
    match f {
        ExportFormat::Json => serde_json::to_string_pretty(&serde_json::json!({
            "format": "s-research/1",
            "state": if r.partial { "partial" } else { "completed" },
            "plan": {
                "question": s.plan.question, "purpose": s.plan.purpose, "mode": s.plan.mode,
                "subtopics": s.plan.subtopics, "queries": s.plan.queries, "providers": s.plan.providers,
            },
            "report": r,
            "sources": s.sources.iter().filter(|x| r.references.contains(&x.id)).collect::<Vec<_>>(),
            "evidence": s.evidence,
            "notes": s.notes,
        }))
        .unwrap_or_default(),
        ExportFormat::Markdown | ExportFormat::Text => {
            let md = f == ExportFormat::Markdown;
            let e = |x: &str| if md { esc_md(x) } else { x.replace(['\r'], "") };
            let h = |n: usize, x: &str| if md { format!("{} {}\n\n", "#".repeat(n), x) } else { format!("{}\n{}\n\n", x, "=".repeat(x.chars().count().min(60))) };
            let mut o = h(1, &e(&r.title));
            o.push_str(&format!("{} · {}\n\n", state, e(&synth)));
            o.push_str(&format!("{}: {}\n\n", t(lang, "Soru", "Question"), e(&r.question)));
            o.push_str(&format!("{}: {}\n\n", t(lang, "Kapsam", "Scope"), e(&r.scope)));
            o.push_str(&h(2, t(lang, "Özet", "Summary")));
            o.push_str(&format!("{}\n\n", e(&r.summary)));
            o.push_str(&h(2, t(lang, "Bulgular", "Findings")));
            for c in &r.claims {
                let tag = if c.kind == ClaimKind::Conflict { t(lang, "Çelişki: ", "Conflict: ") } else { "" };
                let cites: String = c.cites.iter().map(cite_label).collect();
                o.push_str(&format!("- {tag}{} {cites}\n", e(&c.text)));
            }
            o.push('\n');
            for (title, list) in [(t(lang, "Sınırlamalar", "Limitations"), &r.limitations), (t(lang, "Açık sorular", "Open questions"), &r.open_questions)] {
                if !list.is_empty() {
                    o.push_str(&h(2, title));
                    for l in list {
                        o.push_str(&format!("- {}\n", e(l)));
                    }
                    o.push('\n');
                }
            }
            if !r.conclusion.is_empty() {
                o.push_str(&h(2, t(lang, "Sonuç", "Conclusion")));
                o.push_str(&format!("{}\n\n", e(&r.conclusion)));
            }
            o.push_str(&h(2, t(lang, "Kaynaklar", "References")));
            for id in &r.references {
                if let Some(x) = src(id) {
                    let acc = if x.access.read() { "" } else { " *" };
                    // the address is written as text (`<…>` autolink in Markdown is avoided on purpose)
                    o.push_str(&format!("- [{}]{acc} {} — {}\n", x.id, e(&ref_line(x)), e(&x.url)));
                }
            }
            o.push_str(&format!("\n{key}\n"));
            o
        }
        ExportFormat::Html => {
            let mut o = String::from("<!DOCTYPE html>\n<html lang=\"");
            o.push_str(if lang == "tr" { "tr" } else { "en" });
            o.push_str("\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\"><meta name=\"referrer\" content=\"no-referrer\">");
            o.push_str(&format!("<title>{}</title>", esc_html(&r.title)));
            o.push_str("<style>body{font:15px/1.55 system-ui,sans-serif;max-width:46rem;margin:2rem auto;padding:0 1rem}h1{font-size:1.5rem}small{color:#666}li{margin:.3rem 0}</style></head><body>");
            o.push_str(&format!("<h1>{}</h1><p><small>{} · {}</small></p>", esc_html(&r.title), esc_html(state), esc_html(&synth)));
            o.push_str(&format!("<p><b>{}:</b> {}</p><p><b>{}:</b> {}</p>", t(lang, "Soru", "Question"), esc_html(&r.question), t(lang, "Kapsam", "Scope"), esc_html(&r.scope)));
            o.push_str(&format!("<h2>{}</h2><p>{}</p><h2>{}</h2><ul>", t(lang, "Özet", "Summary"), esc_html(&r.summary), t(lang, "Bulgular", "Findings")));
            for c in &r.claims {
                let tag = if c.kind == ClaimKind::Conflict { t(lang, "Çelişki: ", "Conflict: ") } else { "" };
                let cites: String = c.cites.iter().map(cite_label).collect();
                o.push_str(&format!("<li>{}{} <small>{}</small></li>", esc_html(tag), esc_html(&c.text), esc_html(&cites)));
            }
            o.push_str("</ul>");
            for (title, list) in [(t(lang, "Sınırlamalar", "Limitations"), &r.limitations), (t(lang, "Açık sorular", "Open questions"), &r.open_questions)] {
                if !list.is_empty() {
                    o.push_str(&format!("<h2>{title}</h2><ul>"));
                    for l in list {
                        o.push_str(&format!("<li>{}</li>", esc_html(l)));
                    }
                    o.push_str("</ul>");
                }
            }
            if !r.conclusion.is_empty() {
                o.push_str(&format!("<h2>{}</h2><p>{}</p>", t(lang, "Sonuç", "Conclusion"), esc_html(&r.conclusion)));
            }
            o.push_str(&format!("<h2>{}</h2><ol>", t(lang, "Kaynaklar", "References")));
            for id in &r.references {
                if let Some(x) = src(id) {
                    // links only for http(s) addresses S validated; rel blocks referrer and opener
                    let link = if x.url.starts_with("https://") || x.url.starts_with("http://") {
                        format!("<a href=\"{}\" rel=\"noopener noreferrer nofollow\">{}</a>", esc_html(&x.url), esc_html(&x.url))
                    } else {
                        esc_html(&x.url)
                    };
                    let acc = if x.access.read() { "" } else { " *" };
                    o.push_str(&format!("<li>[{}]{acc} {} — {link}</li>", esc_html(&x.id), esc_html(&ref_line(x))));
                }
            }
            o.push_str(&format!("</ol><p><small>{}</small></p></body></html>\n", esc_html(key)));
            o
        }
    }
}
