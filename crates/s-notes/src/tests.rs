//! Engine tests on an in-memory database and synthetic files under `target/` (never the user's notes).
use crate::files::*;
use crate::md::{self, K};
use crate::model::*;
use crate::{Notes, diff, templates};
use s_persistence::Db;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn tmp(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/s-test-notes")
        .join(format!("{name}-{}-{}", std::process::id(), s_persistence::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    s_security::scope::canonical(&d).unwrap()
}
fn engine() -> (Notes, Arc<Db>) {
    let db = Arc::new(Db::open_in_memory("test").unwrap());
    let dir = tmp("ix");
    let kn = Arc::new(s_knowledge::Engine::new(Some(db.clone()), &dir));
    (Notes::new(Some(db.clone()), kn), db)
}
fn new(title: &str, body: &str) -> New {
    New {
        title: title.into(),
        body: body.into(),
        space_id: None,
        folder_id: None,
        project_id: None,
        tags: vec![],
        sources: vec![],
    }
}
fn save(e: &Notes, id: u32, base: u32, body: &str, keep: bool) -> Saved {
    let title = e.get(id.into()).unwrap().note.title;
    e.save(&Save {
        id,
        base,
        title,
        body: body.into(),
        keep,
    })
    .unwrap()
}
fn q(view: View, text: &str) -> Query {
    Query {
        view,
        space_id: None,
        folder_id: None,
        project_id: None,
        tag: None,
        from: None,
        to: None,
        sort: Sort::Updated,
        offset: 0,
        limit: 50,
        text: text.into(),
    }
}

#[test]
fn markdown_events_are_safe() {
    let (ev, cut) = md::events(
        "# Başlık\n<script>alert(1)</script>\n\n[x](javascript:alert(1)) [y](https://a.example) <b onclick=x>b</b>\n\n![p](https://track.example/p.png) ![q](s-file:na0123456789abcdef)\n\n- [x] bitti\n- [ ] açık\n\n> [!WARNING]\n> dikkat\n\n[[Not Adı|görünen]]\n\n```js\nfetch('x')\n```",
    );
    assert!(!cut);
    let has = |k: K, a: &str| ev.iter().any(|e| e.k == k && e.a.as_deref() == Some(a));
    assert!(has(K::Dead, "javascript:alert(1)"), "unsafe scheme is text");
    assert!(has(K::Link, "https://a.example"));
    assert!(has(K::ImgExt, "https://track.example/p.png"), "never loaded");
    assert!(has(K::Img, "na0123456789abcdef"));
    assert!(has(K::Wiki, "Not Adı"));
    assert!(has(K::Quote, "warning"));
    assert!(has(K::Pre, "js"));
    assert_eq!(ev.iter().filter(|e| e.k == K::Task).count(), 2);
    assert!(ev.iter().any(|e| e.k == K::Html && e.v.as_deref().unwrap_or("").contains("<script>")));
    // every opened container is closed
    let opens = ev
        .iter()
        .filter(|e| !matches!(e.k, K::End | K::Text | K::Code | K::Html | K::Break | K::Rule | K::Task | K::FootRef | K::Img | K::ImgExt))
        .count();
    assert_eq!(opens, ev.iter().filter(|e| e.k == K::End).count());
    let none = |_: &str| None;
    let html = md::html("<T>", "<img src=x onerror=alert(1)>\n\n[a](javascript:x)", "tr", &md::Targets { wiki: &none, image: &none });
    assert!(!html.contains("<img src=x") && !html.contains("href=\"javascript"));
    assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;") && html.contains("&lt;T&gt;"));
    assert!(html.contains("Content-Security-Policy") && !html.contains("<script"));
}

#[test]
fn markdown_nesting_and_size_are_bounded() {
    let (ev, _) = md::events(&">".repeat(50_000));
    let mut depth: i32 = 0;
    let mut max = 0;
    for e in &ev {
        if e.k == K::End {
            depth -= 1;
        } else if !matches!(e.k, K::Text | K::Code | K::Html | K::Break | K::Rule) {
            depth += 1;
            max = max.max(depth);
        }
    }
    assert!(max as usize <= md::MAX_NEST, "{max}");
    let (ev, cut) = md::events(&"*a* ".repeat(60_000));
    assert!(cut && ev.len() <= md::MAX_EVENTS + md::MAX_NEST);
}

#[test]
fn rewrite_skips_code_and_keeps_the_rest() {
    let src = "a [x](b.md) `[y](c.md)` ![p](img.png)\n```\n[z](d.md)\n```\nson";
    let out = md::rewrite(src, |img, t, text| Some(format!("<{img}:{t}:{text}>")));
    assert_eq!(out, "a <false:b.md:x> `[y](c.md)` <true:img.png:p>\n```\n[z](d.md)\n```\nson");
    assert_eq!(md::rewrite("şğü ı", |_, _, _| None), "şğü ı");
    let p = md::plain("# Ba\n\n- a\n- b\n\n**k** `c`");
    assert!(p.starts_with("Ba\n\n- a\n- b") && p.contains("k c"));
}

#[test]
fn diff_and_templates() {
    let d = diff::diff("a\nb\nc\n", "a\nB\nc\nd\n");
    assert_eq!((d.added, d.removed), (2, 1));
    assert!(!d.coarse);
    let big_a = (0..3000).map(|i| i.to_string()).collect::<Vec<_>>().join("\n");
    let big_b = (0..3000).map(|i| format!("x{i}")).collect::<Vec<_>>().join("\n");
    assert!(diff::diff(&big_a, &big_b).coarse, "bounded work");
    let v = Vars {
        date: "12.12.2026".into(),
        time: "{{title}}".into(),
        title: "T".into(),
        project: String::new(),
    };
    assert_eq!(templates::fill("{{date}} {{ time }} {{unknown}} {{", &v), "12.12.2026 {{title}} {{unknown}} {{");
    assert!(valid_day("2028-02-29") && !valid_day("2027-02-29") && !valid_day("2026-13-01") && !valid_day("../../x"));
}

#[test]
fn save_conflict_and_revisions() {
    let (e, db) = engine();
    let id = e.create(&new("Günlük çalışma", "ilk")).unwrap();
    let s1 = save(&e, id, 1, "ilk satır ğüşiöç İ", false);
    assert_eq!((s1.revision, s1.conflict), (2, false));
    // an edit based on revision 1 must not overwrite revision 2
    let c = save(&e, id, 1, "eski pencere", false);
    assert!(c.conflict && c.revision == 2);
    assert_eq!(e.get(id.into()).unwrap().body, "ilk satır ğüşiöç İ");
    // automatic history: one per interval, explicit saves always
    save(&e, id, 2, "üç", false);
    assert_eq!(e.revisions(id.into()).unwrap().len(), 1, "within the interval");
    save(&e, id, 3, "dört", true);
    let revs = e.revisions(id.into()).unwrap();
    assert_eq!(revs.len(), 2);
    assert_eq!(e.text(id.into(), revs[0].id.into()).unwrap().body, "üç");
    // restoring keeps what it replaces
    let r = e.revert(id.into(), revs[1].id.into(), 4).unwrap();
    assert!(!r.conflict);
    assert_eq!(e.get(id.into()).unwrap().body, "ilk");
    assert!(e.revisions(id.into()).unwrap().iter().any(|x| e.text(id.into(), x.id.into()).unwrap().body == "dört"));
    // bounded retention, labelled ones first to stay
    e.set_settings(Settings { revision_keep: 5, ..Settings::default() }).unwrap();
    e.label(id.into(), 0, "sürüm A").unwrap();
    let mut base = e.get(id.into()).unwrap().note.revision;
    for i in 0..12 {
        base = save(&e, id, base, &format!("v{i}"), true).revision;
    }
    let revs = e.revisions(id.into()).unwrap();
    assert_eq!(revs.len(), 5);
    assert!(revs.iter().any(|r| r.label == "sürüm A"));
    assert!(db.n_revisions(id.into()).unwrap().len() == 5);
    // limits
    assert!(e.save(&Save { id, base, title: "x".into(), body: "a".repeat(MAX_BODY + 1), keep: false }).is_err());
    assert!(e.save(&Save { id, base, title: "x".into(), body: "a\u{0}".into(), keep: false }).is_err());
    assert!(e.create(&new("", "x")).is_err());
}

#[test]
fn links_survive_renames_and_duplicates_are_asked() {
    let (e, _) = engine();
    let a = e.create(&new("Mimari", "hedef")).unwrap();
    let b = e.create(&new("Kaynak", "bkz. [[mimari]] ve [[Yok]] `[[kod]]`")).unwrap();
    let d = e.get(b.into()).unwrap();
    assert_eq!(d.links.len(), 2, "code is not a link");
    let l = d.links.iter().find(|l| l.label == "mimari").unwrap();
    assert_eq!((l.target_id, l.state), (Some(a), LinkState::Ok));
    assert_eq!(d.links.iter().find(|l| l.label == "Yok").unwrap().state, LinkState::Broken);
    assert_eq!(e.get(a.into()).unwrap().backlinks[0].id, b);
    // rename the target: the link still points to it
    e.save(&Save { id: a, base: 1, title: "Mimari kararlar".into(), body: "hedef".into(), keep: false }).unwrap();
    assert_eq!(e.get(b.into()).unwrap().links.iter().find(|l| l.label == "mimari").unwrap().target_id, Some(a));
    // a note that appears later resolves the broken link
    let y = e.create(&new("yok", "")).unwrap();
    assert_eq!(e.get(b.into()).unwrap().links.iter().find(|l| l.label == "Yok").unwrap().target_id, Some(y));
    // two notes with one title: nothing is guessed
    let t1 = e.create(&new("Toplantı", "1")).unwrap();
    let t2 = e.create(&new("Toplantı", "2")).unwrap();
    let c = e.create(&new("Özet", "[[Toplantı]]")).unwrap();
    let l = e.get(c.into()).unwrap().links.remove(0);
    assert_eq!(l.state, LinkState::Ambiguous);
    assert_eq!(l.candidates.len(), 2);
    e.bind(c.into(), &l.key, t2.into()).unwrap();
    assert_eq!(e.get(c.into()).unwrap().links[0].target_id, Some(t2));
    assert!(e.bind(c.into(), &l.key, c.into()).is_err(), "not to itself");
    // trash: the link says so; permanent deletion breaks it
    e.trash(t2.into()).unwrap();
    assert_eq!(e.get(c.into()).unwrap().links[0].state, LinkState::Trashed);
    let _ = t1;
    let (tk, titles) = e.plan_purge(Some(t2.into())).unwrap();
    assert_eq!(titles, vec!["Toplantı"]);
    assert!(e.purge("0".repeat(32).as_str()).is_err());
    assert_eq!(e.purge(&tk).unwrap(), 1);
    assert!(e.purge(&tk).is_err(), "single use");
    assert_eq!(e.get(c.into()).unwrap().links[0].state, LinkState::Broken);
}

#[test]
fn library_trash_search_and_places() {
    let (e, _) = engine();
    let s = e.save_space(&SpaceInput { id: None, name: "Üniversite".into(), color: "blue".into(), icon: "book".into() }).unwrap();
    let f1 = e.save_folder(&FolderInput { id: None, space_id: s.clone(), parent_id: None, name: "Dersler".into() }).unwrap();
    let f2 = e.save_folder(&FolderInput { id: None, space_id: s.clone(), parent_id: Some(f1.clone()), name: "Fizik".into() }).unwrap();
    // a folder cannot move into its own child
    assert!(matches!(
        e.save_folder(&FolderInput { id: Some(f1.clone()), space_id: s.clone(), parent_id: Some(f2.clone()), name: "Dersler".into() }),
        Err(NoteError::Invalid("nt.err.cycle"))
    ));
    assert!(e.save_space(&SpaceInput { id: None, name: "x".into(), color: "#fff".into(), icon: "note".into() }).is_err());
    let n = e.create(&New { space_id: Some(s.clone()), folder_id: Some(f2.clone()), ..new("Işık ve İnce Kenar", "Kırılma: ÇAĞRI şöyle") }).unwrap();
    assert!(e.create(&New { space_id: None, folder_id: Some(f2.clone()), ..new("x", "") }).is_err(), "folder without its space");
    let other = e.create(&new("Diğer", "başka")).unwrap();
    for text in ["ışık", "IŞIK", "ince", "çağrı", "\"kırılma çağrı\""] {
        let p = e.list(&q(View::All, text)).unwrap();
        assert_eq!(p.items.iter().map(|x| x.id).collect::<Vec<_>>(), vec![n], "{text}");
    }
    assert!(e.list(&q(View::All, "\"çağrı kırılma\"")).unwrap().items.is_empty(), "exact phrase");
    let mut qq = q(View::All, "");
    qq.folder_id = Some(f2.clone());
    assert_eq!(e.list(&qq).unwrap().total, 1);
    // removing a folder keeps the notes, one level up
    assert_eq!(e.remove_folder(&f2).unwrap(), 1);
    assert_eq!(e.get(n.into()).unwrap().note.folder_id, Some(f1.clone()));
    // trash: gone from lists and search, back on restore
    e.trash(n.into()).unwrap();
    assert!(e.list(&q(View::All, "ışık")).unwrap().items.is_empty());
    assert_eq!(e.list(&q(View::Trash, "")).unwrap().total, 1);
    assert!(e.kn.note(n.into()).is_err(), "Knowledge does not show it either");
    assert!(e.change(n.into(), &Change::Favorite { on: true }).is_err());
    e.remove_space(&s).unwrap();
    e.restore(n.into()).unwrap();
    let back = e.get(n.into()).unwrap().note;
    assert_eq!((back.space_id, back.folder_id), (None, None), "its place is gone: no place");
    assert_eq!(e.list(&q(View::All, "ışık")).unwrap().total, 1);
    e.change(other.into(), &Change::Pinned { on: true }).unwrap();
    assert_eq!(e.list(&q(View::All, "")).unwrap().items[0].id, other, "pinned first");
    e.change(other.into(), &Change::Tags { tags: vec!["fizik".into(), "Fizik".into()] }).unwrap();
    assert_eq!(e.get(other.into()).unwrap().note.tags, vec!["fizik"]);
    assert!(e.change(other.into(), &Change::AddSource { source: Source::Web { title: "x".into(), url: "javascript:alert(1)".into(), doi: None, accessed_at: None } }).is_err());
    assert!(e.change(other.into(), &Change::AddSource { source: Source::Web { title: "x".into(), url: "https://u:p@a.example".into(), doi: None, accessed_at: None } }).is_err());
    e.change(other.into(), &Change::AddSource { source: Source::Web { title: "Kaynak".into(), url: "https://a.example/b".into(), doi: Some("10.1/x".into()), accessed_at: Some(1.0) } }).unwrap();
    assert_eq!(e.get(other.into()).unwrap().sources.len(), 1);
}

#[test]
fn daily_notes_and_templates() {
    let (e, _) = engine();
    let v = Vars { date: "12 Aralık".into(), ..Vars::default() };
    let a = e.daily("2026-12-12", "tr", &v).unwrap();
    assert_eq!(e.daily("2026-12-12", "tr", &v).unwrap(), a, "one per day");
    assert!(e.get(a.into()).unwrap().body.contains("Bugünkü hedefler"));
    assert!(e.daily("2026-02-30", "tr", &v).is_err());
    // a replaced built-in template is used for the next day
    e.save_template(&TemplateInput { id: None, base: Some("daily".into()), name: "Benim günüm".into(), body: "# {{title}}\n".into() }).unwrap();
    let b = e.daily("2026-12-13", "tr", &v).unwrap();
    assert_eq!(e.get(b.into()).unwrap().body, "# 2026-12-13\n");
    assert!(e.save_template(&TemplateInput { id: None, base: Some("shell".into()), name: "x".into(), body: "".into() }).is_err());
    assert_eq!(e.daily_month("2026-12").unwrap().len(), 2);
    // a daily note leaving the trash after its day was taken becomes an ordinary note
    e.trash(a.into()).unwrap();
    let c = e.daily("2026-12-12", "en", &v).unwrap();
    assert_ne!(a, c);
    e.restore(a.into()).unwrap();
    assert_eq!(e.get(a.into()).unwrap().note.daily, None);
    assert_eq!(e.templates("tr").unwrap().len(), 10);
}

#[test]
fn import_and_export_stay_in_their_folders() {
    let (e, db) = engine();
    let src = tmp("vault");
    std::fs::create_dir_all(src.join("Dersler")).unwrap();
    std::fs::create_dir_all(src.join(".obsidian")).unwrap();
    std::fs::write(src.join(".obsidian/app.md"), "gizli").unwrap();
    std::fs::write(src.join("Ana.md"), "---\ntags: [ders, fizik]\n---\nBkz [Optik](Dersler/Optik%20abcdefabcdefabcdefabcdefabcdefab.md) ve ![şekil](resim.png)").unwrap();
    std::fs::write(src.join("Dersler/Optik abcdefabcdefabcdefabcdefabcdefab.md"), "\u{feff}Işık\r\nkırılır").unwrap();
    std::fs::write(src.join("Dersler/notlar.txt"), "düz metin").unwrap();
    std::fs::write(src.join("resim.png"), b"\x89PNG\r\n\x1a\n0000").unwrap();
    std::fs::write(src.join("program.exe"), b"MZ").unwrap();
    std::fs::write(src.join("büyük.md"), "x".repeat(IMPORT_FILE as usize + 1)).unwrap();
    let plan = e.plan_import(&src).unwrap();
    assert_eq!((plan.notes, plan.pictures, plan.skipped, plan.folders), (3, 1, 1, 1));
    let done = e.run_import(&ImportInput { token: plan.token.clone(), space_id: None, duplicates: Duplicates::Skip }, &mut |_, _| {}).unwrap();
    assert_eq!((done.notes, done.pictures, done.failed), (3, 1, 0));
    assert!(e.run_import(&ImportInput { token: plan.token, space_id: None, duplicates: Duplicates::Skip }, &mut |_, _| {}).is_err(), "single use");
    let ana = e.list(&q(View::All, "")).unwrap().items.into_iter().find(|x| x.title == "Ana").unwrap();
    let d = e.get(ana.id.into()).unwrap();
    assert!(d.body.contains("[[Optik]]") && d.body.contains("](s-file:na"), "{}", d.body);
    assert_eq!(d.note.tags, vec!["ders", "fizik"]);
    assert_eq!(d.links[0].target_title.as_deref(), Some("Optik"));
    assert_eq!(d.attachments.len(), 1);
    let optik = e.list(&q(View::All, "kırılır")).unwrap().items.remove(0);
    assert_eq!(e.get(optik.id.into()).unwrap().body, "Işık\nkırılır");
    assert!(optik.folder_id.is_some());
    // the same folder again: the same notes are skipped
    let again = e.plan_import(&src).unwrap();
    assert_eq!(again.duplicates, 3);
    let d2 = e.run_import(&ImportInput { token: again.token, space_id: None, duplicates: Duplicates::Skip }, &mut |_, _| {}).unwrap();
    assert_eq!((d2.notes, d2.skipped), (0, 3));
    assert_eq!(std::fs::read_to_string(src.join("Dersler/notlar.txt")).unwrap(), "düz metin", "originals unchanged");
    // export: a new folder, never overwriting, safe names, relative links
    let out = tmp("out");
    let tricky = e.create(&new("CON", "a")).unwrap();
    let dots = e.create(&new("..\\..\\x:y*?", "b")).unwrap();
    let p = e.plan_export(&ExportInput { what: What::All {}, format: Format::Markdown, attachments: true }).unwrap();
    assert_eq!(p.notes, 5);
    let r = e.run_export(&p.token, &out, "S Notlar", "tr").unwrap();
    let dir = out.join(&r.folder);
    assert_eq!((r.notes, r.attachments), (5, 1));
    let files: Vec<String> = walk(&dir);
    assert!(files.iter().all(|f| s_security::scope::is_within(Path::new(f), &dir)));
    assert!(files.iter().any(|f| f.ends_with("_CON.md")));
    assert!(files.iter().any(|f| f.ends_with("..-..-x-y--.md") || f.contains("x-y")), "{files:?}");
    let ana_md = files.iter().find(|f| f.ends_with("Ana.md")).unwrap();
    let text = std::fs::read_to_string(ana_md).unwrap();
    assert!(text.contains("](Dersler/Optik.md)") && text.contains("](../attachments/"), "{text}");
    let p2 = e.plan_export(&ExportInput { what: What::All {}, format: Format::Html, attachments: false }).unwrap();
    let r2 = e.run_export(&p2.token, &out, "S Notlar", "tr").unwrap();
    assert_ne!(r.folder, r2.folder, "an existing folder is never written into");
    let _ = (tricky, dots, db);
}

fn walk(d: &Path) -> Vec<String> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(d).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            v.extend(walk(&p));
        } else {
            v.push(p.to_string_lossy().into_owned());
        }
    }
    v
}

#[test]
fn attachments_are_bounded() {
    let (e, _) = engine();
    let id = e.create(&new("Ek", "")).unwrap();
    let a = e.attach_bytes(id.into(), "a/b\\..\\c.png", b"\x89PNG\r\n\x1a\nxx").unwrap();
    assert_eq!((a.name.as_str(), a.mime.as_str(), a.previewable), ("ab..c.png", "image/png", true));
    assert!(e.attach_bytes(id.into(), "x.exe", b"MZ").is_err());
    assert!(e.attach_bytes(id.into(), "run.js.", b"1").is_err());
    assert!(e.attach_bytes(id.into(), "big.bin", &vec![0; MAX_FILE as usize + 1]).is_err());
    let svg = e.attach_bytes(id.into(), "x.svg", b"<svg onload=alert(1)>").unwrap();
    assert!(!svg.previewable && e.picture(&svg.id).is_err(), "SVG is never shown");
    assert_eq!(e.picture(&a.id).unwrap().0, "image/png");
    assert!(e.picture("../../etc").is_err());
    e.detach(&a.id).unwrap();
    assert!(e.picture(&a.id).is_err());
}
