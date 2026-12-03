//! Engine tests on small synthetic fixtures in temp folders (never the user's documents). The real
//! `s-knowledge-parse` helper is used when it has been built next to the test binary (`cargo build -p
//! s-knowledge-parse`); otherwise the PDF/Office cases are reported as skipped by the assertions' messages.
use crate::discover::Limits;
use crate::engine::{Engine, EngineError, now_ms};
use crate::model::*;
use s_persistence::Db;
use s_persistence::projects::ProjectScanRow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// Fixtures live under the workspace `target/` folder: the system temp folder is inside AppData, which can never be a
/// knowledge source (rules::forbidden_root).
fn tmp(name: &str) -> PathBuf {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("target")
        .join("s-test-knowledge");
    let d = base.join(format!("{name}-{}-{}", std::process::id(), now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    s_security::scope::canonical(&d).unwrap()
}

/// Stored-only ZIP (enough for OOXML fixtures).
fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    let (mut out, mut cd) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let off = out.len() as u32;
        let d = data.as_bytes();
        let hdr = |sig: u32, central: bool| {
            let mut h = sig.to_le_bytes().to_vec();
            h.extend_from_slice(if central {
                &[20, 0, 20, 0, 0, 0, 0, 0][..]
            } else {
                &[20, 0, 0, 0, 0, 0][..]
            });
            h.extend_from_slice(&[0; 8]);
            h.extend_from_slice(&(d.len() as u32).to_le_bytes());
            h.extend_from_slice(&(d.len() as u32).to_le_bytes());
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h
        };
        out.extend(hdr(0x0403_4b50, false));
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(d);
        cd.extend(hdr(0x0201_4b50, true));
        cd.extend_from_slice(&[0; 12]);
        cd.extend_from_slice(&off.to_le_bytes());
        cd.extend_from_slice(name.as_bytes());
    }
    let at = out.len() as u32;
    out.extend_from_slice(&cd);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(cd.len() as u32).to_le_bytes());
    out.extend_from_slice(&at.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

fn engine(dir: &Path) -> (Arc<Engine>, Arc<Db>) {
    let db = Arc::new(Db::open(&dir.join("s.db"), "t").unwrap().0);
    let e = Arc::new(Engine::new(Some(db.clone()), dir));
    // the PDF/Office paths are part of the contract: the helper must exist (`cargo test --workspace` builds it;
    // alone: `cargo build -p s-knowledge-parse`)
    let h = crate::helper::test_helper().expect("s-knowledge-parse.exe next to the test binary");
    e.set_helper(Some(h));
    (e, db)
}

fn index(e: &Arc<Engine>, source: Option<i64>) -> String {
    let (tx, rx) = mpsc::channel();
    e.start_index(
        source,
        Arc::new(move |_, r: &str| {
            let _ = tx.send(r.to_string());
        }),
    )
    .unwrap();
    rx.recv_timeout(Duration::from_secs(60))
        .expect("index finished")
}

fn q(text: &str) -> SearchQuery {
    SearchQuery {
        text: text.into(),
        scope: SearchScope::All,
        project_id: None,
        kind: None,
        tag: None,
        source_id: None,
        from: None,
        to: None,
        offset: 0,
        limit: 20,
    }
}

fn state_of(e: &Engine, name: &str) -> DocState {
    let p = e
        .documents(&DocQuery {
            source_id: None,
            project_id: None,
            kind: None,
            state: None,
            tag: None,
            sort: DocSort::Name,
            offset: 0,
            limit: 200,
        })
        .unwrap();
    p.docs
        .iter()
        .find(|d| d.name == name)
        .unwrap_or_else(|| panic!("{name} not listed"))
        .state
}

fn fixture(src: &Path) {
    std::fs::create_dir_all(src.join("docs/adr")).unwrap();
    std::fs::write(
        src.join("README.md"),
        "# Proje S\nIŞIK sensörü ve [mimari karar](docs/adr/0001-veri.md) için bkz.\n",
    )
    .unwrap();
    std::fs::write(
        src.join("docs/adr/0001-veri.md"),
        "# ADR 1: Veri\nKarar: yerel SQLite. Işık ölçümü burada değil.",
    )
    .unwrap();
    std::fs::write(
        src.join("docs/notlar.txt"),
        "Çağrı merkezi ve ağ topolojisi notları.",
    )
    .unwrap();
    std::fs::write(
        src.join("docs/xss.md"),
        "<img src=x onerror=alert(1)> <script>alert('x')</script> güvenlik",
    )
    .unwrap();
    std::fs::write(
        src.join("docs/benzer.md"),
        "Işık ölçümü ve sensör kalibrasyonu (bağlantı yok).",
    )
    .unwrap();
    std::fs::write(src.join("docs/secrets.md"), "isim yüzünden okunmaz").unwrap();
    std::fs::write(
        src.join("docs/deploy.md"),
        format!("deploy: token ghp_{}", "x".repeat(36)),
    )
    .unwrap();
    std::fs::write(src.join("docs/bos.md"), "").unwrap();
    std::fs::write(src.join("docs/eski.doc"), "binary").unwrap();
    std::fs::write(src.join(".env"), "SECRET=1").unwrap();
    std::fs::write(src.join("main.rs"), "fn main() {}").unwrap();
    let docx = zip(&[(
        "word/document.xml",
        "<w:document><w:body><w:p><w:r><w:t>Bütçe raporu İstanbul</w:t></w:r></w:p></w:body></w:document>",
    )]);
    std::fs::write(src.join("docs/butce.docx"), docx).unwrap();
    std::fs::write(src.join("docs/bozuk.pdf"), b"%PDF-1.4\nnot really").unwrap();
}

#[test]
fn source_grant_index_search_and_states() {
    let dir = tmp("flow");
    let src = dir.join("kaynak");
    std::fs::create_dir_all(&src).unwrap();
    fixture(&src);
    let (e, db) = engine(&dir);

    // nothing exists until a previewed plan is confirmed
    assert!(matches!(
        e.start_index(None, Arc::new(|_, _| {})),
        Err(EngineError::Invalid(_))
    ));
    let plan = e.plan_folder(&src).unwrap();
    assert!(
        plan.documents >= 10 && plan.sensitive == 1 && plan.metadata_only == 1,
        "{plan:?}"
    );
    assert!(e.sources().unwrap().is_empty(), "a preview grants nothing");
    assert!(matches!(
        e.add_source("f".repeat(32).as_str()),
        Err(EngineError::Token(_))
    ));
    let s = e.add_source(&plan.token).unwrap();
    assert!(
        matches!(e.add_source(&plan.token), Err(EngineError::Token(_))),
        "single use"
    );
    assert_eq!(index(&e, Some(s.id as i64)), "ok");

    assert_eq!(state_of(&e, "README.md"), DocState::Indexed);
    assert_eq!(state_of(&e, "secrets.md"), DocState::Sensitive, "by name");
    assert_eq!(state_of(&e, "deploy.md"), DocState::Sensitive, "by content");
    assert_eq!(state_of(&e, "bos.md"), DocState::Empty);
    assert_eq!(state_of(&e, "eski.doc"), DocState::Unsupported);
    assert_eq!(state_of(&e, "butce.docx"), DocState::Indexed);
    assert_eq!(state_of(&e, "bozuk.pdf"), DocState::Corrupt);
    // nothing of sensitive documents is stored
    let dump: i64 = db.kx_stats().unwrap().text_bytes;
    assert!(dump > 0);
    for name in ["secrets.md", "deploy.md"] {
        let p = e
            .documents(&DocQuery {
                source_id: None,
                project_id: None,
                kind: None,
                state: None,
                tag: None,
                sort: DocSort::Name,
                offset: 0,
                limit: 200,
            })
            .unwrap();
        let d = p.docs.iter().find(|d| d.name == name).unwrap();
        assert!(db.kx_doc_text(d.id as i64).unwrap().is_none(), "{name}");
    }
    assert!(e.search(&q("ghp")).unwrap().hits.is_empty());

    // Turkish folding both ways, phrase, prefix, filters, snippets
    for t in ["ışık", "IŞIK", "isik", "Işık"] {
        let r = e.search(&q(t)).unwrap();
        assert_eq!(r.hits.len(), 3, "{t}: README, ADR, benzer");
    }
    let r = e.search(&q("\"ışık ölçümü\"")).unwrap();
    assert_eq!(r.hits.len(), 2);
    let r = e.search(&q("topolo")).unwrap();
    assert_eq!(r.hits.len(), 1, "prefix while typing");
    let r = e.search(&q("cagri")).unwrap();
    assert_eq!(r.hits[0].title, "notlar.txt");
    assert!(r.hits[0].snippet.iter().any(|s| s.hit && s.text == "Çağrı"));
    let mut md_only = q("ışık");
    md_only.kind = Some(DocKind::Text);
    assert!(e.search(&md_only).unwrap().hits.is_empty());
    assert_eq!(e.search(&q("istanbul bütçe")).unwrap().hits.len(), 1);
    // the title boosts: the ADR's heading is its title
    assert!(
        e.search(&q("veri")).unwrap().hits[0]
            .title
            .starts_with("ADR 1")
    );
    // FTS syntax in input is inert
    for bad in ["a OR b", "NEAR(x y)", "x*", "\"", "col:val", "-x ^y"] {
        let _ = e.search(&q(bad));
    }
    assert!(matches!(e.search(&q("   ")), Err(EngineError::Invalid(_))));
    // XSS text is returned as plain text segments (rendered as text by the UI)
    let r = e.search(&q("güvenlik")).unwrap();
    let joined: String = r.hits[0].snippet.iter().map(|s| s.text.as_str()).collect();
    assert!(
        joined.contains("<script>"),
        "kept verbatim as text, never interpreted"
    );

    // relationships: README → ADR is a verified Markdown reference; similar words create nothing
    let readme = e.search(&q("proje")).unwrap().hits[0].id;
    let det = e.document(readme as i64).unwrap();
    assert_eq!(det.refs.len(), 1);
    assert!(det.refs[0].name.starts_with("ADR 1"));
    assert!(det.preview.as_deref().unwrap().contains("IŞIK"));
    let g = e.graph(None, 200).unwrap();
    let benzer = g
        .nodes
        .iter()
        .find(|n| n.label.starts_with("benzer"))
        .unwrap()
        .id
        .clone();
    assert!(
        !g.edges
            .iter()
            .any(|x| (x.a == benzer || x.b == benzer) && x.rel != GraphRel::Contains),
        "no similarity edges"
    );
    assert!(
        g.edges
            .iter()
            .any(|x| x.rel == GraphRel::References && x.origin == LinkOrigin::Markdown)
    );
    assert!(g.nodes.iter().any(|n| n.kind == GraphNodeKind::Adr));

    // open/reveal path validation
    assert!(
        e.doc_path(readme as i64)
            .unwrap()
            .as_path()
            .starts_with(&src)
    );
    let sens = e
        .documents(&DocQuery {
            source_id: None,
            project_id: None,
            kind: None,
            state: Some(DocState::Sensitive),
            tag: None,
            sort: DocSort::Name,
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert!(matches!(
        e.doc_path(sens.docs[0].id as i64),
        Err(EngineError::Invalid(_))
    ));
    let other = e
        .documents(&DocQuery {
            source_id: None,
            project_id: None,
            kind: Some(DocKind::Other),
            state: None,
            tag: None,
            sort: DocSort::Name,
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert!(matches!(
        e.doc_path(other.docs[0].id as i64),
        Err(EngineError::Invalid(_))
    ));

    // incremental: unchanged → nothing re-read; edited → re-indexed; deleted → missing
    std::fs::write(src.join("docs/notlar.txt"), "Yeni içerik: yapay sinir ağı.").unwrap();
    std::fs::remove_file(src.join("docs/benzer.md")).unwrap();
    assert_eq!(index(&e, None), "ok");
    assert!(e.search(&q("çağrı")).unwrap().hits.is_empty());
    assert_eq!(e.search(&q("sinir")).unwrap().hits.len(), 1);
    assert_eq!(state_of(&e, "benzer.md"), DocState::Missing);
    assert_eq!(
        e.search(&q("kalibrasyonu")).unwrap().hits.len(),
        0,
        "missing text removed"
    );

    // revoke: every derived row of the source goes
    let before = db.kx_size().unwrap();
    assert!(before > 0);
    let removed = e.remove_source(s.id as i64).unwrap();
    assert!(removed >= 10);
    assert_eq!(db.kx_stats().unwrap().docs, 0);
    assert!(e.search(&q("ışık")).unwrap().hits.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn junctions_cloud_and_root_rules() {
    let dir = tmp("junction");
    let src = dir.join("src");
    let outside = dir.join("outside");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("gizli.md"), "dışarıdaki içerik").unwrap();
    std::fs::write(src.join("ic.md"), "içerideki içerik").unwrap();
    let ok = std::process::Command::new(std::env::var_os("ComSpec").unwrap_or("cmd.exe".into()))
        .args(["/d", "/c", "mklink", "/J"])
        .arg(src.join("kacis"))
        .arg(&outside)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let (e, _db) = engine(&dir);
    let plan = e.plan_folder(&src).unwrap();
    if ok {
        assert_eq!(plan.links_skipped, 1);
    }
    e.add_source(&plan.token).unwrap();
    assert_eq!(index(&e, None), "ok");
    assert_eq!(
        e.search(&q("içerik")).unwrap().hits.len(),
        1,
        "nothing behind the junction"
    );
    assert!(e.search(&q("dışarıdaki")).unwrap().hits.is_empty());
    // roots that can never be granted
    for bad in [
        PathBuf::from(r"C:\"),
        PathBuf::from(r"C:\Windows"),
        PathBuf::from(std::env::var("USERPROFILE").unwrap_or(r"C:\Users\x".into())),
    ] {
        assert!(e.plan_folder(&bad).is_err(), "{bad:?}");
    }
    assert!(e.plan_file(&src.join("ic.md")).is_ok());
    std::fs::write(src.join("app.exe"), "MZ").unwrap();
    std::fs::write(src.join("passwords.txt"), "x").unwrap();
    assert!(e.plan_file(&src.join("app.exe")).is_err());
    assert!(e.plan_file(&src.join("passwords.txt")).is_err());
    // the test-mode exception covers only `s-test-*` folders directly in its base
    let temp = std::env::temp_dir().join(format!("s-test-know-{}", std::process::id()));
    let plain = std::env::temp_dir().join(format!("know-plain-{}", std::process::id()));
    std::fs::create_dir_all(&temp).unwrap();
    std::fs::create_dir_all(&plain).unwrap();
    assert!(
        e.plan_folder(&temp).is_err(),
        "AppData is refused by default"
    );
    e.allow_test_roots_in(Some(std::env::temp_dir()));
    assert!(e.plan_folder(&temp).is_ok());
    assert!(e.plan_folder(&plain).is_err(), "only s-test-* folders");
    e.allow_test_roots_in(None);
    let _ = std::fs::remove_dir_all(&temp);
    let _ = std::fs::remove_dir_all(&plain);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn project_needs_its_own_grant_and_notes_link() {
    let dir = tmp("project");
    let root = dir.join("projeler");
    let proj = root.join("afet");
    std::fs::create_dir_all(proj.join("docs/reports")).unwrap();
    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::write(proj.join("README.md"), "# Afet\nDeprem erken uyarı.").unwrap();
    std::fs::write(proj.join("docs/reports/PHASE_01.md"), "Rapor: deprem testi").unwrap();
    std::fs::write(
        proj.join("src/kod.md"),
        "kaynak klasörü (yalnız tüm-proje kapsamı)",
    )
    .unwrap();
    let (e, db) = engine(&dir);
    let rid = db.root_add(&root.to_string_lossy(), "parent").unwrap();
    db.project_upsert_scan(&ProjectScanRow {
        id: "p0000000000000001".into(),
        root_id: rid,
        path: proj.to_string_lossy().into(),
        name: "Afet".into(),
        scan: "{}".into(),
        status: "available".into(),
    })
    .unwrap();
    // registered, but no content access yet
    assert!(e.sources().unwrap().is_empty());
    assert!(matches!(
        e.start_index(None, Arc::new(|_, _| {})),
        Err(EngineError::Invalid(_))
    ));
    let plan = e.plan_project("p0000000000000001", false).unwrap();
    assert_eq!(
        (plan.documents, plan.included.clone()),
        (2, vec!["docs".to_string()])
    );
    e.add_source(&plan.token).unwrap();
    assert_eq!(index(&e, None), "ok");
    let pk = e.project("p0000000000000001").unwrap();
    assert_eq!((pk.docs, pk.indexed, pk.reports.len()), (2, 2, 1));
    assert!(
        e.search(&q("kaynak klasörü")).unwrap().hits.is_empty(),
        "src not in docs scope"
    );
    assert!(e.plan_project("p-unknown", false).is_err());

    // notes: CRUD, tags, wiki + user links, backlinks, project filter, search
    let mut input = NoteInput {
        title: "Toplantı".into(),
        body: "Deprem **uyarı** kararı. Bkz [[Plan]]".into(),
        project_id: Some("p0000000000000001".into()),
        favorite: true,
        tags: vec!["karar".into(), "Karar".into()],
    };
    let n1 = e.create_note(&input).unwrap();
    assert_eq!(n1.note.tags, vec!["karar"], "duplicate tags folded");
    assert!(
        n1.links
            .iter()
            .any(|l| l.origin == LinkOrigin::Wiki && l.broken)
    );
    let n2 = e
        .create_note(&NoteInput {
            title: "Plan".into(),
            body: "plan".into(),
            project_id: None,
            favorite: false,
            tags: vec![],
        })
        .unwrap();
    let n1d = e.note(n1.note.id as i64).unwrap();
    assert!(
        n1d.links
            .iter()
            .any(|l| l.origin == LinkOrigin::Wiki && !l.broken && l.target_id == Some(n2.note.id))
    );
    assert_eq!(e.note(n2.note.id as i64).unwrap().backlinks.len(), 1);
    let readme = e
        .search(&q("afet"))
        .unwrap()
        .hits
        .into_iter()
        .find(|h| h.kind == HitKind::Document)
        .unwrap();
    let link = e
        .link(n1.note.id as i64, TargetKind::Document, readme.id as i64)
        .unwrap();
    assert_eq!(e.document(readme.id as i64).unwrap().notes.len(), 1);
    assert!(matches!(
        e.link(n1.note.id as i64, TargetKind::Note, n1.note.id as i64),
        Err(EngineError::Invalid(_))
    ));
    let r = e.search(&q("uyarı")).unwrap();
    assert!(
        r.hits.iter().any(|h| h.kind == HitKind::Note)
            && r.hits.iter().any(|h| h.kind == HitKind::Document)
    );
    let mut notes_only = q("uyarı");
    notes_only.scope = SearchScope::Notes;
    assert!(
        e.search(&notes_only)
            .unwrap()
            .hits
            .iter()
            .all(|h| h.kind == HitKind::Note)
    );
    let g = e.graph(Some("p0000000000000001"), 100).unwrap();
    assert!(
        g.edges
            .iter()
            .any(|x| x.rel == GraphRel::Links && x.origin == LinkOrigin::User)
    );
    assert!(g.edges.iter().any(|x| x.rel == GraphRel::Tagged));
    assert!(
        g.nodes
            .iter()
            .any(|n| n.kind == GraphNodeKind::Project && n.label == "Afet")
    );
    // invalid note input
    input.title = " ".into();
    assert!(e.create_note(&input).is_err());
    input.title = "x".into();
    input.project_id = Some("p-nope".into());
    assert!(e.create_note(&input).is_err());
    input.project_id = None;
    input.tags = vec!["<script>".into()];
    assert!(e.create_note(&input).is_err());
    input.tags = vec![];
    input.body = "a\u{0}b".into();
    assert!(e.create_note(&input).is_err());
    // retrieval adapter: bounded local passages only
    let p = e.retrieve("deprem", Some("p0000000000000001"), 3).unwrap();
    assert!(!p.is_empty() && p.len() <= 3 && p.iter().all(|x| x.passage.chars().count() <= 600));
    // clearing the index keeps notes (and their search); deleting a note touches no file
    assert!(e.clear_index().unwrap() >= 2);
    assert!(
        e.search(&q("uyarı"))
            .unwrap()
            .hits
            .iter()
            .all(|h| h.kind == HitKind::Note)
    );
    e.unlink(link as i64).unwrap();
    e.delete_note(n1.note.id as i64).unwrap();
    assert!(matches!(
        e.note(n1.note.id as i64),
        Err(EngineError::NotFound)
    ));
    assert!(proj.join("README.md").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn limits_cancel_and_helper_timeout() {
    let dir = tmp("limits");
    let src = dir.join("cok");
    std::fs::create_dir_all(&src).unwrap();
    for i in 0..300 {
        std::fs::write(
            src.join(format!("n{i}.md")),
            format!("not {i} içerik kelime"),
        )
        .unwrap();
    }
    let (e, db) = engine(&dir);
    e.set_limits(Limits {
        workers: 1,
        ..Limits::default()
    });
    let plan = e.plan_folder(&src).unwrap();
    let s = e.add_source(&plan.token).unwrap();
    let (tx, rx) = mpsc::channel();
    e.start_index(
        None,
        Arc::new(move |_, r: &str| {
            let _ = tx.send(r.to_string());
        }),
    )
    .unwrap();
    assert!(
        matches!(
            e.start_index(None, Arc::new(|_, _| {})),
            Err(EngineError::Busy)
        ),
        "one job at a time"
    );
    e.cancel();
    let r = rx.recv_timeout(Duration::from_secs(60)).unwrap();
    assert!(r == "cancelled" || r == "ok", "{r}");
    if r == "cancelled" {
        assert!(
            e.documents(&DocQuery {
                source_id: None,
                project_id: None,
                kind: None,
                state: Some(DocState::Missing),
                tag: None,
                sort: DocSort::Name,
                offset: 0,
                limit: 5
            })
            .unwrap()
            .docs
            .is_empty(),
            "a cancelled walk infers nothing"
        );
    }
    // document limit → result "limit", no missing inference
    e.set_limits(Limits {
        max_docs: 10,
        ..Limits::default()
    });
    assert_eq!(index(&e, Some(s.id as i64)), "limit");
    // index size budget
    e.clear_index().unwrap();
    e.set_limits(Limits {
        max_index_bytes: 200,
        ..Limits::default()
    });
    assert_eq!(index(&e, None), "limit");
    assert!(db.kx_stats().unwrap().text_bytes <= 200);
    // helper time limit
    if let Some(h) = crate::helper::test_helper() {
        let pdf = dir.join("pdf");
        std::fs::create_dir_all(&pdf).unwrap();
        std::fs::write(
            pdf.join("a.pdf"),
            b"%PDF-1.4\n1 0 obj << >> endobj trailer << /Root 1 0 R >>\n%%EOF",
        )
        .unwrap();
        e.set_limits(Limits {
            timeout: Duration::from_millis(1),
            ..Limits::default()
        });
        e.set_helper(Some(h));
        let p = e.plan_folder(&pdf).unwrap();
        let ps = e.add_source(&p.token).unwrap();
        index(&e, Some(ps.id as i64));
        assert_eq!(state_of(&e, "a.pdf"), DocState::Timeout);
    }
    // without the helper, complex formats are reported unsupported (never parsed in S's process)
    let _ = std::fs::remove_dir_all(&dir);
}
