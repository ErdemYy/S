use crate::addr::{self, Engine, Nav, Typed};
use crate::bookmarks_html;
use crate::download::{self, Risk};
use crate::gateway::{self, Command, ToS};
use crate::memory::{self, Act, Facts, Keep, Mode, Saver};
use crate::perm::{Decision, Kind};
use crate::session::{Guard, Recovery, Snapshot, TabLayout};
use crate::store::Store;
use crate::tabs::{Life, Tabs};
use crate::taskman::{self, Owner, ProcKind};
use std::path::Path;

#[test]
fn typed_input_resolves_to_address_search_or_refusal() {
    let e = Engine::DuckDuckGo;
    assert_eq!(
        addr::resolve("github.com", e),
        Typed::Go("https://github.com/".into())
    );
    assert_eq!(
        addr::resolve("localhost:5173/app", e),
        Typed::Go("http://localhost:5173/app".into())
    );
    assert_eq!(
        addr::resolve("127.0.0.1:8080", e),
        Typed::Go("http://127.0.0.1:8080/".into())
    );
    assert_eq!(
        addr::resolve("192.168.1.10", e),
        Typed::Go("http://192.168.1.10/".into())
    );
    assert_eq!(
        addr::resolve("https://example.org/a?b=1", e),
        Typed::Go("https://example.org/a?b=1".into())
    );
    assert_eq!(
        addr::resolve("about:blank", e),
        Typed::Go("about:blank".into())
    );
    assert_eq!(
        addr::resolve("s-browser://settings", e),
        Typed::Internal("settings".into())
    );
    assert!(
        matches!(addr::resolve("rust ownership", e), Typed::Search(u) if u == "https://duckduckgo.com/?q=rust+ownership")
    );
    assert!(matches!(addr::resolve("örnek", e), Typed::Search(_)));
    assert!(matches!(
        addr::resolve("C:\\Windows\\win.ini", e),
        Typed::Search(_)
    ));
    for bad in [
        "javascript:alert(1)",
        "file:///C:/Windows/win.ini",
        "data:text/html,<b>x</b>",
        "edge://settings",
        "view-source:https://a.com",
        "chrome://gpu",
        "vbscript:msgbox",
    ] {
        assert_eq!(
            addr::resolve(bad, e),
            Typed::Refused("brw.err.scheme".into()),
            "{bad}"
        );
    }
    assert_eq!(
        addr::resolve("   ", e),
        Typed::Refused("brw.err.empty".into())
    );
    assert_eq!(
        addr::resolve(&"a".repeat(9000), e),
        Typed::Refused("brw.err.tooLong".into())
    );
    assert!(
        addr::resolve("q", Engine::Google)
            .eq(&Typed::Search("https://www.google.com/search?q=q".into()))
    );
    // the query is encoded, not interpreted
    assert!(
        matches!(addr::resolve("a&b=c #x", Engine::Bing), Typed::Search(u) if u == "https://www.bing.com/search?q=a%26b%3Dc+%23x")
    );
}

#[test]
fn page_navigation_policy_blocks_local_and_privileged_schemes() {
    assert_eq!(addr::nav_policy("https://a.example/"), Nav::Allow);
    assert_eq!(addr::nav_policy("http://127.0.0.1:3000/"), Nav::Allow);
    assert_eq!(addr::nav_policy("about:blank"), Nav::Allow);
    assert_eq!(
        addr::nav_policy("https://sbrowser.invalid/index.html"),
        Nav::Block
    );
    assert_eq!(addr::nav_policy("http://SBrowser.Invalid/"), Nav::Block);
    assert_eq!(addr::nav_policy("blob:https://a.example/123"), Nav::Allow);
    for b in [
        "file:///C:/x",
        "javascript:void(0)",
        "data:text/html,x",
        "edge://flags",
        "chrome://settings",
        "devtools://x",
        "view-source:https://a",
        "s-browser://settings",
        "ms-appx-web:///x",
        "about:config",
    ] {
        assert_eq!(addr::nav_policy(b), Nav::Block, "{b}");
    }
    assert_eq!(addr::nav_policy("mailto:a@b.example"), Nav::External);
    assert_eq!(addr::nav_policy("zoommtg://join"), Nav::External);
    assert!(addr::external_refused("ms-settings"));
    assert!(addr::external_refused("search-ms"));
    assert!(addr::external_refused("MS-MSDT"));
    assert!(!addr::external_refused("mailto"));
}

#[test]
fn address_display_shows_punycode_for_confusable_hosts() {
    let s = addr::show("https://xn--bcher-kva.example/").unwrap();
    assert_eq!(s.host, "bücher.example");
    assert!(s.warning.is_none() && s.https);
    let tr = addr::show("https://xn--rnek-4qa.com.tr/").unwrap();
    assert_eq!(tr.host, "örnek.com.tr");
    // Cyrillic "аррӏе" imitating "apple"
    let fake = addr::show("https://xn--80ak6aa92e.com/").unwrap();
    assert_eq!(fake.host, "xn--80ak6aa92e.com");
    assert_eq!(fake.warning.as_deref(), Some("brw.warn.idn"));
    // mixed Latin + Cyrillic in one label
    let mixed = addr::show(&format!(
        "https://{}/",
        idna::domain_to_ascii("pаypal.com").unwrap()
    ))
    .unwrap();
    assert!(mixed.host.starts_with("xn--") && mixed.warning.is_some());
    // a real Cyrillic name is shown as Cyrillic
    let ru = addr::show(&format!(
        "https://{}/",
        idna::domain_to_ascii("пример.рф").unwrap()
    ))
    .unwrap();
    assert_eq!(ru.host, "пример.рф");
    let cred = addr::show("https://bank.example@evil.example/").unwrap();
    assert_eq!(cred.host, "evil.example");
    assert_eq!(cred.warning.as_deref(), Some("brw.warn.credentials"));
    assert!(!cred.rest.contains("bank"));
    assert!(!addr::show("http://a.example/").unwrap().https);
}

#[test]
fn redaction_removes_secrets_before_storage() {
    assert_eq!(
        addr::redact("https://u:p@a.example/cb?code=1&state=2&page=3&X-Amz-Signature=z"),
        "https://a.example/cb?page=3"
    );
    assert_eq!(
        addr::redact("https://a.example/?token=abc"),
        "https://a.example/"
    );
    assert_eq!(
        addr::origin("https://a.example:8443/x?y"),
        Some("https://a.example:8443".into())
    );
    assert_eq!(addr::origin("file:///c:/x"), None);
}

#[test]
fn tab_model_order_pins_groups_and_reopen() {
    let mut t = Tabs::new();
    let a = t.open("https://a.example/", "A", None).unwrap();
    let b = t.open("https://b.example/", "B", None).unwrap();
    let c = t.open("https://c.example/", "C", Some(a)).unwrap();
    assert_eq!(
        t.tabs.iter().map(|x| x.id).collect::<Vec<_>>(),
        vec![a, c, b]
    );
    assert_eq!(
        t.get(a).unwrap().life,
        Life::Discarded,
        "records start without an engine view"
    );
    t.activate(a).unwrap();
    t.activate(b).unwrap();
    assert_eq!(t.last_used(), Some(a));
    t.set_pinned(b, true).unwrap();
    assert_eq!(t.tabs[0].id, b);
    t.move_to(b, 2).unwrap();
    assert_eq!(t.tabs[0].id, b, "pinned tabs stay first");
    let g = t.group_new(&[a, c], "İş", "orange").unwrap();
    assert_eq!(t.get(c).unwrap().group, Some(g));
    t.group_collapse(g, true).unwrap();
    t.activate(c).unwrap();
    assert!(!t.groups[0].collapsed, "activating a tab opens its group");
    assert_eq!(t.others(a), vec![c], "pinned tabs survive close-others");
    assert_eq!(t.right_of(b), vec![a, c]);
    let next = t.close(c, true).unwrap();
    assert!(next.is_some());
    assert_eq!(t.closed.len(), 1);
    let r = t.reopen().unwrap().unwrap();
    assert_eq!(t.get(r).unwrap().url, "https://c.example/");
    assert_eq!(t.get(r).unwrap().group, Some(g));
    assert_eq!(t.search("b.exa"), vec![b]);
    let d = t.duplicate(a).unwrap();
    assert_eq!(t.index(d), Some(t.index(a).unwrap() + 1));
    t.ungroup(g);
    assert!(t.groups.is_empty());
    for _ in 0..crate::tabs::MAX_TABS {
        let _ = t.open("https://x.example/", "", None);
    }
    assert!(t.open("https://x.example/", "", None).is_err(), "tab limit");
}

fn facts(id: u32, life: Life, hidden_min: i64) -> Facts {
    Facts {
        id,
        life,
        visible: false,
        pinned: false,
        hidden_since_ms: 1_000_000_000 - hidden_min * 60_000,
        audible: false,
        capturing: false,
        downloading: false,
        keep_awake: false,
        host: "a.example".into(),
        devtools: false,
        web: true,
    }
}

#[test]
fn memory_saver_is_conservative_and_respects_protections() {
    let now = 1_000_000_000;
    let s = Saver::preset(Mode::Balanced);
    assert!(!s.discard, "balanced never discards automatically");
    let tabs = vec![
        facts(1, Life::Background, 20),
        facts(2, Life::Background, 5),
        Facts {
            visible: true,
            ..facts(3, Life::Active, 999)
        },
        Facts {
            audible: true,
            ..facts(4, Life::Background, 999)
        },
        Facts {
            capturing: true,
            ..facts(5, Life::Background, 999)
        },
        Facts {
            downloading: true,
            ..facts(6, Life::Background, 999)
        },
        Facts {
            keep_awake: true,
            ..facts(7, Life::Background, 999)
        },
        Facts {
            host: "docs.work.example".into(),
            ..facts(8, Life::Background, 999)
        },
        Facts {
            web: false,
            ..facts(9, Life::Background, 999)
        },
        facts(10, Life::Sleeping, 999),
    ];
    let s = Saver {
        never: vec!["work.example".into()],
        ..s
    };
    let acts = memory::decide(&s, &tabs, now);
    assert!(acts.contains(&(1, Act::Sleep)));
    assert!(
        !acts.iter().any(|(i, _)| [2, 3, 5, 7, 8, 9, 10].contains(i)),
        "{acts:?}"
    );
    assert!(
        acts.contains(&(4, Act::LowMemory)),
        "media keeps running with the low target"
    );
    assert!(acts.contains(&(6, Act::LowMemory)));
    assert!(!acts.iter().any(|(_, a)| *a == Act::Discard));
    // maximum savings discards old tabs and enforces the live limit, never pinned ones
    let m = Saver::preset(Mode::MaxSavings);
    let mut many: Vec<Facts> = (1..=10)
        .map(|i| facts(i, Life::Background, i as i64))
        .collect();
    many[9].pinned = true;
    many[9].hidden_since_ms = now - 90 * 60_000;
    let acts = memory::decide(&m, &many, now);
    let discarded: Vec<u32> = acts
        .iter()
        .filter(|(_, a)| *a == Act::Discard)
        .map(|(i, _)| *i)
        .collect();
    assert_eq!(discarded.len(), 10 - 6, "{acts:?}");
    assert!(
        !discarded.contains(&10),
        "pinned tab never discarded automatically"
    );
    // manual sleep: the user's choice overrides media protection but not capture or visibility
    assert_eq!(memory::manual_sleep(&s, &tabs[3]), Ok(()));
    assert_eq!(memory::manual_sleep(&s, &tabs[4]), Err(Keep::Capture));
    assert_eq!(memory::manual_sleep(&s, &tabs[2]), Err(Keep::Visible));
    // presets cannot be bent through the custom fields
    let tricked = Saver {
        mode: Mode::Balanced,
        discard: true,
        sleep_after_min: 0,
        ..s.clone()
    }
    .sanitized();
    assert!(!tricked.discard && tricked.sleep_after_min == 15);
    let custom = Saver {
        mode: Mode::Custom,
        sleep_after_min: 0,
        max_live: 1,
        never: vec!["HTTPS://Ex.com/x".into(), "bad host!".into()],
        ..s
    }
    .sanitized();
    assert_eq!((custom.sleep_after_min, custom.max_live), (1, 2));
    assert_eq!(custom.never, vec!["ex.com".to_string()]);
}

#[test]
fn download_names_paths_and_risk() {
    assert_eq!(
        download::sanitize_name("..\\..\\Windows\\evil.exe"),
        "evil.exe"
    );
    assert_eq!(download::sanitize_name("a/b/c:d?.txt"), "c_d_.txt");
    assert_eq!(download::sanitize_name("CON.txt"), "download_CON_txt");
    assert_eq!(
        download::sanitize_name("photo\u{202e}gpj.exe"),
        "photogpj.exe"
    );
    assert_eq!(download::sanitize_name("  ...  "), "download");
    assert!(download::sanitize_name(&format!("{}.pdf", "x".repeat(400))).ends_with(".pdf"));
    let dir = Path::new("C:\\dl");
    let taken = |p: &Path| p.ends_with("a.txt") || p.ends_with("a (1).txt");
    assert_eq!(
        download::unique_path(dir, "a.txt", taken).unwrap(),
        dir.join("a (2).txt")
    );
    assert!(download::inside(dir, &dir.join("x.zip")));
    assert!(!download::inside(dir, Path::new("C:\\dl\\..\\x.zip")));
    assert!(!download::inside(dir, Path::new("C:\\other\\x.zip")));
    assert_eq!(download::risk("setup.EXE"), Risk::Executable);
    assert_eq!(download::risk("run.ps1"), Risk::Executable);
    assert_eq!(download::risk("budget.xlsm"), Risk::Macro);
    assert_eq!(download::risk("a.zip"), Risk::Archive);
    assert_eq!(download::risk("a.pdf"), Risk::Normal);
}

#[test]
fn session_snapshot_restores_lazily_and_guard_detects_loops() {
    let mut t = Tabs::new();
    let a = t.open("https://a.example/", "A", None).unwrap();
    let b = t.open("https://b.example/", "B", None).unwrap();
    let _i = t.open("s-browser://settings", "", None).unwrap();
    let _f = t.open("file:///C:/x", "", None).unwrap();
    t.set_pinned(a, true).unwrap();
    t.group_new(&[b], "G", "teal").unwrap();
    t.activate(b).unwrap();
    let snap = Snapshot::capture(
        &t,
        TabLayout::Vertical,
        true,
        Some((10, 10, 800, 600)),
        false,
        None,
    );
    assert_eq!(snap.tabs.len(), 3, "file: is not saved");
    let json = serde_json::to_string(&snap).unwrap();
    let back: Snapshot = serde_json::from_str(&json).unwrap();
    let back = back.sanitized().unwrap();
    let r = back.restore(None);
    assert_eq!(r.tabs.len(), 3);
    assert!(
        r.tabs
            .iter()
            .all(|x| x.life == Life::Discarded && !x.loaded),
        "nothing loads before it is shown"
    );
    assert_eq!(r.get(r.active.unwrap()).unwrap().url, "https://b.example/");
    assert!(r.tabs[0].pinned);
    assert_eq!(r.groups.len(), 1);
    let skipped = back.restore(back.active);
    assert!(!skipped.tabs.iter().any(|x| x.url == "https://b.example/"));
    // tampered file: unknown fields are refused, bad entries dropped
    assert!(
        serde_json::from_str::<Snapshot>(&json.replace("\"version\"", "\"evil\":1,\"version\""))
            .is_err()
    );
    let mut bad = back.clone();
    bad.tabs.push(crate::session::SavedTab {
        url: "javascript:alert(1)".into(),
        title: "x".into(),
        pinned: false,
        group: Some(99),
        space: None,
    });
    bad.window = Some((0, 0, 5, 5));
    let bad = bad.sanitized().unwrap();
    assert_eq!(bad.tabs.len(), 3);
    assert!(bad.window.is_none());
    let (r1, g1) = Guard::start(None);
    assert_eq!(r1, Recovery::Clean);
    let (r2, g2) = Guard::start(Some(g1));
    assert_eq!(r2, Recovery::Crashed);
    let (r3, _) = Guard::start(Some(g2));
    assert_eq!(r3, Recovery::Loop);
    assert_eq!(Guard::start(Some(Guard::clean_exit())).0, Recovery::Clean);
}

#[test]
fn store_history_bookmarks_spaces_and_profile_isolation() {
    let dir = std::env::temp_dir().join(format!("s-browser-unit-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let db = dir.join("browser.db");
    let s = Store::open(&db, "default").unwrap();
    let p = s.profile_add("İş", "teal").unwrap();
    assert_eq!(p, "p1");
    let w = Store::open(&db, &p).unwrap();
    s.add_visit("https://a.example/", "A", None).unwrap();
    s.add_visit("https://a.example/", "A2", None).unwrap();
    s.add_visit("https://b.example/x", "Bee", None).unwrap();
    assert!(s.add_visit("file:///c:/x", "f", None).is_err());
    assert_eq!(
        s.history_count().unwrap(),
        2,
        "repeat within a minute updates the row"
    );
    assert_eq!(
        w.history_count().unwrap(),
        0,
        "profiles do not share history"
    );
    assert_eq!(s.history("bee", None, None, 50, 0).unwrap().len(), 1);
    assert_eq!(
        s.history("%", None, None, 50, 0).unwrap().len(),
        2,
        "LIKE wildcards are neutralised"
    );
    let f = s.bm_folder(None, "Dev").unwrap();
    let b1 = s
        .bm_add(Some(f), "Docs", "https://docs.example/", None)
        .unwrap();
    let _b2 = s
        .bm_add(Some(f), "Repo", "https://repo.example/", None)
        .unwrap();
    assert!(s.bm_add(None, "x", "javascript:alert(1)", None).is_err());
    let sub = s.bm_folder(Some(f), "Sub").unwrap();
    assert!(
        s.bm_move(f, Some(sub), 0).is_err(),
        "a folder cannot move into itself"
    );
    s.bm_move(b1, Some(f), 5).unwrap();
    assert_eq!(s.bm_list(Some(f)).unwrap().last().unwrap().id, b1);
    let sug = s.suggest("doc", 5).unwrap();
    assert!(sug[0].bookmark && sug[0].url == "https://docs.example/");
    assert!(w.suggest("doc", 5).unwrap().is_empty());
    let html = bookmarks_html::export(&s.bm_tree().unwrap());
    assert!(html.contains("<H3>Dev</H3>") && html.contains("HREF=\"https://docs.example/\""));
    assert_eq!(
        s.bm_delete(f).unwrap(),
        4,
        "folder removed with its contents"
    );
    let sp = s.space_add("AFET360", "orange", "A").unwrap();
    assert!(
        s.space_add("afet360", "teal", "").is_err(),
        "duplicate name"
    );
    assert!(
        s.space_add("X", "#ff00ff", "").is_err(),
        "colour from the token list only"
    );
    s.link_add(sp, "Panel", "https://panel.example/").unwrap();
    s.space_project(sp, Some(("prj_01", "AFET360"))).unwrap();
    assert!(s.space_project(sp, Some(("../x", "x"))).is_err());
    s.space_profile(sp, Some(&p)).unwrap();
    assert!(s.space_profile(sp, Some("p9")).is_err());
    assert!(w.spaces().unwrap().is_empty(), "spaces are per profile");
    s.set_perm("https://cam.example", Kind::Camera, Some(Decision::Allow))
        .unwrap();
    assert!(
        s.set_perm(
            "https://cam.example/path",
            Kind::Camera,
            Some(Decision::Allow)
        )
        .is_err()
    );
    assert_eq!(
        s.perm("https://cam.example", Kind::Camera).unwrap(),
        Some(Decision::Allow)
    );
    assert_eq!(
        w.perm("https://cam.example", Kind::Camera).unwrap(),
        None,
        "permissions do not cross profiles"
    );
    assert_eq!(
        s.perm("https://other.example", Kind::Camera).unwrap(),
        None,
        "nor origins"
    );
    let t1 = s.tile_add("A", "https://a.example/").unwrap();
    let t2 = s.tile_add("B", "https://b.example/").unwrap();
    s.tile_order(&[t2, t1]).unwrap();
    assert!(s.tile_order(&[t2]).is_err());
    assert_eq!(s.tiles().unwrap()[0].id, t2);
    let d = s
        .dl_add("https://a.example", "a.zip", "C:\\dl\\a.zip", "archive")
        .unwrap();
    assert_eq!(
        s.dl_remove(Some(d)).unwrap(),
        0,
        "a running download cannot be removed from the list"
    );
    assert_eq!(s.dl_mark_interrupted().unwrap(), 1);
    assert_eq!(s.dl_remove(None).unwrap(), 1);
    let mut st = s.settings();
    st.history_days = 0;
    st.saver.mode = Mode::MaxSavings;
    let saved = s.set_settings(&st).unwrap();
    assert_eq!(saved.history_days, 1);
    assert_eq!(
        Store::open(&db, "default").unwrap().settings().saver,
        Saver::preset(Mode::MaxSavings)
    );
    assert!(s.profile_forget("default").is_err());
    s.profile_forget(&p).unwrap();
    assert!(
        s.space(sp).unwrap().profile.is_none(),
        "space falls back to visual grouping"
    );
    assert!(Store::open(&db, "../x").is_err());
    drop((s, w));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bookmark_import_is_bounded_and_keeps_web_links_only() {
    let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><p>
<DT><H3 ADD_DATE="1">Work &amp; Life</H3>
<DL><p>
  <DT><A HREF="https://a.example/?x=1&amp;y=2" ADD_DATE="2">A &lt;site&gt;</A>
  <DT><A HREF="javascript:alert(document.cookie)">bad</A>
  <DT><H3>Inner</H3><DL><p><DT><A href='http://b.example/'>B<script>alert(1)</script></A></DL><p>
</DL><p>
<DT><A HREF="file:///C:/secret.txt">file</A>
<DT><A HREF="https://c.example/">C</A>
</DL>"#;
    let p = bookmarks_html::parse(html);
    assert_eq!(p.items.len(), 3);
    assert_eq!(p.skipped, 2);
    assert_eq!(p.items[0].path, vec!["Work & Life".to_string()]);
    assert_eq!(p.items[0].url, "https://a.example/?x=1&y=2");
    assert_eq!(p.items[0].title, "A <site>");
    assert_eq!(
        p.items[1].path,
        vec!["Work & Life".to_string(), "Inner".to_string()]
    );
    assert_eq!(
        p.items[1].title, "Balert(1)",
        "markup inside a title is text, never executed"
    );
    assert!(p.items[2].path.is_empty());
    let s = Store::in_memory("default").unwrap();
    assert_eq!(s.bm_import("Imported", &p.items).unwrap(), 3);
    let deep = "<DL>".repeat(100) + "<A HREF=\"https://d.example/\">d</A>";
    let d = bookmarks_html::parse(&deep);
    assert!(d.truncated && d.items[0].path.len() < bookmarks_html::MAX_DEPTH);
    let out = bookmarks_html::export(&[bookmarks_html::Node::Link {
        title: "<img onerror=x>".into(),
        url: "https://e.example/\"><x".into(),
        added_s: 0,
    }]);
    assert!(out.contains("&lt;img onerror=x&gt;") && out.contains("&quot;&gt;&lt;x"));
}

#[test]
fn gateway_contract_is_closed_and_bounded() {
    let ok = ToS::AskPlan {
        task: gateway::AskTask::Summarize,
        question: String::new(),
        content: "text".into(),
        url: Some("https://a.example/p".into()),
        target: None,
        lang: "tr".into(),
    };
    assert!(ok.valid());
    assert!(
        !ToS::AskPlan {
            task: gateway::AskTask::Ask,
            question: String::new(),
            content: " ".into(),
            url: None,
            target: None,
            lang: "tr".into()
        }
        .valid()
    );
    assert!(
        !ToS::AskPlan {
            task: gateway::AskTask::Ask,
            question: "q".into(),
            content: String::new(),
            url: Some("file:///c:/x".into()),
            target: None,
            lang: "tr".into()
        }
        .valid()
    );
    assert!(
        !ToS::SaveNote {
            title: "t".into(),
            url: "https://a.example/".into(),
            text: "x".repeat(gateway::MAX_TEXT + 1)
        }
        .valid()
    );
    assert!(
        !ToS::AskRun {
            token: "t".into(),
            digest: "zz".into()
        }
        .valid()
    );
    assert!(
        !ToS::Vision {
            png: "AAAA".into(),
            origin: "https://a.example/path".into()
        }
        .valid()
    );
    // unknown operations or fields never parse
    assert!(serde_json::from_str::<ToS>(r#"{"op":"runCommand","cmd":"calc"}"#).is_err());
    assert!(serde_json::from_str::<ToS>(r#"{"op":"projects","extra":1}"#).is_err());
    assert!(serde_json::from_str::<Command>(r#"{"cmd":"eval","js":"1"}"#).is_err());
    assert!(
        Command::Open {
            url: "https://github.com/".into()
        }
        .valid()
    );
    for bad in [
        "file:///c:/x",
        "javascript:alert(1)",
        "s-browser://settings",
        "mailto:x@y.z",
    ] {
        assert!(!Command::Open { url: bad.into() }.valid(), "{bad}");
    }
    assert!(
        !Command::TranslateSelection {
            target: "tr;rm".into()
        }
        .valid()
    );
    let a = gateway::link_pipe("S-1-5-21-1", None);
    assert_ne!(a, gateway::link_pipe("S-1-5-21-2", None));
    assert_ne!(a, gateway::link_pipe("S-1-5-21-1", Some("C:/t/s-test-a")));
    assert_ne!(
        gateway::cmd_pipe("S-1", "C:/d", "default"),
        gateway::cmd_pipe("S-1", "C:/d", "p1")
    );
    let d1 = gateway::digest("ollama", "m", "127.0.0.1", "abc");
    assert_eq!(d1.len(), 64);
    assert_ne!(d1, gateway::digest("ollama", "m", "127.0.0.1", "abd"));
    assert_ne!(
        gateway::digest("a", "bc", "", ""),
        gateway::digest("ab", "c", "", ""),
        "fields are length-delimited"
    );
    let f = gateway::frame(b"{}");
    assert_eq!(gateway::read_frame(&mut &f[..], 16).unwrap(), b"{}");
    assert!(
        gateway::read_frame(&mut &gateway::frame(&[b'x'; 32])[..], 16).is_err(),
        "oversized frame refused"
    );
}

#[test]
fn task_manager_never_splits_a_shared_renderer() {
    let main = [(1, 10), (2, 20), (3, 30)];
    assert_eq!(
        taskman::owner(ProcKind::Renderer, &[10, 99], &main),
        Owner::Tab(vec![1])
    );
    assert_eq!(
        taskman::owner(ProcKind::Renderer, &[20, 30], &main),
        Owner::Shared(vec![2, 3])
    );
    assert_eq!(
        taskman::owner(ProcKind::Renderer, &[77], &main),
        Owner::Unknown
    );
    assert_eq!(taskman::owner(ProcKind::Gpu, &[10], &main), Owner::Browser);
    assert_eq!(taskman::cpu_percent(0, 10_000_000, 2000), Some(50.0));
    assert_eq!(taskman::cpu_percent(5, 1, 1000), None);
    assert_eq!(ProcKind::from_engine(4), ProcKind::Gpu);
}

#[test]
fn permission_kinds_map_engine_values_and_defaults() {
    assert_eq!(Kind::from_engine(1), Some(Kind::Microphone));
    assert_eq!(Kind::from_engine(2), Some(Kind::Camera));
    assert_eq!(Kind::from_engine(0), None);
    assert_eq!(Kind::Camera.default_decision(), Decision::Ask);
    assert_eq!(Kind::Popups.default_decision(), Decision::Block);
    assert_eq!(Kind::Autoplay.default_decision(), Decision::Engine);
    for k in Kind::ALL {
        assert_eq!(Kind::parse(k.key()), Some(k));
    }
    let mut g = crate::perm::SessionGrants::default();
    g.set("https://a.example", Kind::Camera, Decision::Allow);
    assert_eq!(
        g.get("https://a.example", Kind::Camera),
        Some(Decision::Allow)
    );
    assert_eq!(g.get("https://b.example", Kind::Camera), None);
}

#[test]
fn gateway_base64_decoder_is_strict() {
    use crate::gateway::b64_decode;
    assert_eq!(b64_decode("").unwrap(), b"");
    assert_eq!(b64_decode("Zg==").unwrap(), b"f");
    assert_eq!(b64_decode("Zm8=").unwrap(), b"fo");
    assert_eq!(b64_decode("Zm9vYmFy").unwrap(), b"foobar");
    for bad in ["Zg=", "Zg==Zg==", "Z===", "Zm9v YmFy", "Zm9v\nYmFy", "@@@@"] {
        assert!(b64_decode(bad).is_none(), "{bad}");
    }
}

#[test]
fn address_bar_refuses_the_interface_origin() {
    for x in [
        "https://sbrowser.invalid/index.html",
        "sbrowser.invalid",
        "HTTP://SBROWSER.INVALID/x",
    ] {
        assert!(
            matches!(addr::resolve(x, Engine::DuckDuckGo), Typed::Refused(_)),
            "{x}"
        );
    }
    assert!(matches!(
        addr::resolve("example.com", Engine::DuckDuckGo),
        Typed::Go(_)
    ));
}

#[test]
fn gateway_research_draft_is_bounded_and_never_private() {
    use crate::gateway::ToS;
    let ok = |private: bool, url: &str, text: &str, lang: &str| {
        ToS::Research {
            title: "t".into(),
            url: url.into(),
            text: text.into(),
            related: true,
            private,
            lang: lang.into(),
        }
        .valid()
    };
    assert!(ok(false, "https://example.org/a", "chosen text", "tr"));
    assert!(
        !ok(true, "https://example.org/a", "chosen text", "tr"),
        "a private window is refused"
    );
    assert!(!ok(false, "file:///C:/x", "chosen text", "tr"));
    assert!(!ok(false, "https://example.org/a", "   ", "tr"));
    assert!(!ok(
        false,
        "https://example.org/a",
        &"x".repeat(crate::gateway::MAX_TEXT + 1),
        "tr"
    ));
    assert!(!ok(false, "https://example.org/a", "chosen text", "de"));
    // closed shape: an extra field (an instruction, a provider, a budget) is refused
    assert!(serde_json::from_str::<ToS>(r#"{"op":"research","title":"","url":"https://a.org/","text":"x","related":false,"private":false,"lang":"tr","run":true}"#).is_err());
}
