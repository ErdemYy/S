//! Read-only comparison of two session documents.
use crate::model::*;

fn list<T: PartialEq>(
    out: &mut Vec<Diff>,
    what: &str,
    a: &[T],
    b: &[T],
    same: impl Fn(&T, &T) -> bool,
    label: impl Fn(&T) -> String,
) {
    let mut push = |change, l: String| {
        out.push(Diff {
            what: what.into(),
            change,
            label: l,
        })
    };
    for x in a {
        match b.iter().find(|y| same(x, y)) {
            None => push(Change::Removed, label(x)),
            Some(y) if x != y => push(Change::Changed, label(y)),
            _ => {}
        }
    }
    for y in b {
        if !a.iter().any(|x| same(x, y)) {
            push(Change::Added, label(y));
        }
    }
}

fn one(out: &mut Vec<Diff>, what: &str, differs: bool, label: &str) {
    if differs {
        out.push(Diff {
            what: what.into(),
            change: Change::Changed,
            label: label.into(),
        });
    }
}

/// What changed from `a` to `b`.
pub fn compare(a: &Doc, b: &Doc) -> Vec<Diff> {
    let mut o = vec![];
    one(
        &mut o,
        "details",
        (&a.name, &a.description, a.kind, a.icon, a.color, &a.tags)
            != (&b.name, &b.description, b.kind, b.icon, b.color, &b.tags),
        &b.name,
    );
    one(&mut o, "project", a.project_id != b.project_id, "");
    one(&mut o, "workspace", a.workspace_id != b.workspace_id, "");
    // an app whose only difference is its place is a layout change
    let bare = |v: &[App]| -> Vec<App> {
        v.iter()
            .map(|x| App {
                slot: None,
                ..x.clone()
            })
            .collect()
    };
    list(
        &mut o,
        "apps",
        &bare(&a.apps),
        &bare(&b.apps),
        |x, y| x.key == y.key,
        |x| x.label.clone(),
    );
    for y in &b.apps {
        let moved = a.apps.iter().any(|x| x.key == y.key && x.slot != y.slot);
        one(&mut o, "layout", moved, &y.label);
    }
    let empty = Browser::default();
    let (wa, wb) = (
        a.browser.as_ref().unwrap_or(&empty),
        b.browser.as_ref().unwrap_or(&empty),
    );
    list(
        &mut o,
        "browser",
        &wa.tabs,
        &wb.tabs,
        |x, y| x.url == y.url,
        |x| s_browser::addr::redact(&x.url),
    );
    one(
        &mut o,
        "browserView",
        (&wa.space, wa.split, &wa.groups) != (&wb.space, wb.split, &wb.groups),
        wb.space.as_deref().unwrap_or(""),
    );
    list(
        &mut o,
        "terminals",
        &a.terminals,
        &b.terminals,
        |x, y| (&x.name, &x.shell, &x.project_id) == (&y.name, &y.shell, &y.project_id),
        |x| x.name.clone(),
    );
    list(
        &mut o,
        "services",
        &a.services,
        &b.services,
        |x, y| x.id == y.id,
        |x| x.label.clone(),
    );
    list(
        &mut o,
        "ai",
        &a.ai,
        &b.ai,
        |x, y| x.id == y.id,
        |x| x.label.clone(),
    );
    list(
        &mut o,
        "knowledge",
        &a.knowledge,
        &b.knowledge,
        |x, y| (x.kind, x.id) == (y.kind, y.id),
        |x| x.label.clone(),
    );
    list(
        &mut o,
        "research",
        &a.research,
        &b.research,
        |x, y| (x.kind, &x.id) == (y.kind, &y.id),
        |x| x.label.clone(),
    );
    one(&mut o, "focus", a.focus != b.focus, "");
    one(&mut o, "notes", a.notes != b.notes, "");
    o
}
