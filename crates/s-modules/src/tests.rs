use crate::ModuleState::*;
use crate::*;

const CAT: Catalog = &[
    ("aa.read", ModuleRisk::Read, ModuleConsent::None),
    ("aa.write", ModuleRisk::Confirm, ModuleConsent::EachTime),
];
const S: &str = "0.9.0-beta.4";
const NONE: Binding = Binding { commands: &[] };

fn m(id: &str) -> ModuleManifest {
    ModuleManifest {
        id: id.into(),
        name: format!("mod.{id}"),
        version: "1.2.0".into(),
        requires_s: S.into(),
        dependencies: vec![],
        provides: vec![],
        permissions: vec![],
        routes: vec![],
        settings: vec![],
        events: vec![],
        resources: vec![],
        policy: ModulePolicy::Optional,
        budget: ModuleBudget {
            active_mb: 1,
            idle_mb: 0,
            processes: 0,
        },
        platforms: vec![ModulePlatform::Windows],
    }
}
fn dep(id: &str, v: &str, optional: bool) -> ModuleDependency {
    ModuleDependency {
        id: id.into(),
        min_version: v.into(),
        optional,
    }
}
fn perm(c: &str, risk: ModuleRisk, consent: ModuleConsent) -> ModulePermission {
    ModulePermission {
        capability: c.into(),
        risk,
        scope: ModuleScope::OwnData,
        consent,
    }
}
fn reg(ms: Vec<ModuleManifest>) -> Registry {
    let mut r = Registry::new(CAT, S);
    for x in ms {
        r.register(x, NONE).unwrap();
    }
    r.resolve(&[]);
    r
}
fn st(r: &Registry, id: &str) -> (ModuleState, Option<ModuleWhy>) {
    let i = r.list().into_iter().find(|x| x.manifest.id == id).unwrap();
    (i.state, i.why)
}

#[test]
fn versions_order_like_semver() {
    let v = [
        "0.9.0-alpha.1",
        "0.9.0-beta.2",
        "0.9.0-beta.10",
        "0.9.0",
        "0.10.0",
        "1.0.0",
    ];
    for w in v.windows(2) {
        assert!(Ver::parse(w[0]) < Ver::parse(w[1]), "{w:?}");
    }
    for bad in [
        "1",
        "1.2",
        "1.2.3.4",
        "a.b.c",
        "1.2.3-",
        "+1.2.3",
        "1.2.3-x/y",
    ] {
        assert_eq!(Ver::parse(bad), None, "{bad}");
    }
}

#[test]
fn manifests_cannot_claim_more_than_the_host_allows() {
    use ManifestError as E;
    let bad = |f: &dyn Fn(&mut ModuleManifest)| {
        let mut x = m("aa");
        f(&mut x);
        x.check(CAT, S).err()
    };
    assert_eq!(bad(&|_| {}), None);
    for id in ["", "A", "a b", "../x", "ünicode", "x\\y"] {
        assert_eq!(bad(&|x| x.id = id.into()), Some(E::Id), "{id}");
    }
    assert_eq!(
        bad(&|x| x.requires_s = "1.0.0".into()),
        Some(E::NeedsNewerS)
    );
    assert_eq!(bad(&|x| x.version = "new".into()), Some(E::Version));
    let own = || vec![dep("aa", "1.0.0", false)];
    assert_eq!(bad(&|x| x.dependencies = own()), Some(E::Dependency));
    assert_eq!(
        bad(&|x| x.provides = vec!["other.read".into()]),
        Some(E::Capability)
    );
    for r in [
        "https://x",
        "#/aa?b",
        "#/../x",
        "javascript:x",
        "#/%2e",
        "C:\\x",
    ] {
        assert_eq!(bad(&|x| x.routes = vec![r.into()]), Some(E::Route), "{r}");
    }
    let dll = || vec!["C:\\evil.dll".to_owned()];
    assert_eq!(bad(&|x| x.resources = dll()), Some(E::Resource));
    assert_eq!(bad(&|x| x.platforms.clear()), Some(E::Platform));
    let p = |cap: &str, risk, consent| bad(&|x| x.permissions = vec![perm(cap, risk, consent)]);
    use {ModuleConsent as C, ModuleRisk as R};
    assert_eq!(p("aa.read", R::Read, C::None), None);
    assert_eq!(
        p("shell.run", R::Confirm, C::EachTime),
        Some(E::UnknownCapability)
    );
    assert_eq!(p("aa.write", R::Read, C::EachTime), Some(E::Understated));
    assert_eq!(p("aa.write", R::Confirm, C::None), Some(E::Understated));
    // unknown fields (e.g. an executable to load) are refused, not ignored
    let mut j = serde_json::to_value(m("aa")).unwrap();
    assert!(serde_json::from_value::<ModuleManifest>(j.clone()).is_ok());
    j["main"] = "plugin.dll".into();
    assert!(serde_json::from_value::<ModuleManifest>(j).is_err());
}

#[test]
fn duplicates_and_overlapping_claims_are_refused() {
    let mut r = Registry::new(CAT, S);
    let mut a = m("aa");
    a.routes = vec!["#/aa".into()];
    r.register(a.clone(), Binding { commands: &["aa_"] })
        .unwrap();
    assert_eq!(r.register(a, NONE), Err(RegError::Duplicate));
    let mut b = m("bb");
    b.routes = vec!["#/aa".into()];
    assert_eq!(r.register(b, NONE), Err(RegError::Conflict));
    let same = Binding {
        commands: &["aa_x"],
    };
    assert_eq!(r.register(m("bb"), same), Err(RegError::Conflict));
}

#[test]
fn dependencies_decide_what_can_run() {
    let with = |id: &str, d: Vec<ModuleDependency>| {
        let mut x = m(id);
        x.dependencies = d;
        x
    };
    let mut r = reg(vec![
        with(
            "cc",
            vec![dep("bb", "1.0.0", false), dep("zz", "1.0.0", true)],
        ),
        with("bb", vec![dep("aa", "1.0.0", false)]),
        m("aa"),
        with("old", vec![dep("aa", "2.0.0", false)]),
        with("lost", vec![dep("zz", "1.0.0", false)]),
        with("xx", vec![dep("yy", "1.0.0", false)]),
        with("yy", vec![dep("xx", "1.0.0", false)]),
        with("after", vec![dep("xx", "1.0.0", false)]),
    ]);
    for id in ["aa", "bb", "cc"] {
        assert_eq!(st(&r, id), (Available, None), "{id}");
    }
    assert_eq!(st(&r, "old").1, Some(ModuleWhy::Version));
    assert_eq!(st(&r, "lost").1, Some(ModuleWhy::Dependency));
    for id in ["xx", "yy", "after"] {
        assert_eq!(st(&r, id), (Disabled, Some(ModuleWhy::Cycle)), "{id}");
    }
    assert_eq!(r.set_enabled("aa", false), Err(RegError::NeededBy));
    r.set_enabled("cc", false).unwrap();
    r.set_enabled("bb", false).unwrap();
    assert_eq!(r.set_enabled("cc", true), Err(RegError::Needs));
    assert_eq!(r.off(), ["bb", "cc"]);
    // a stored choice survives a restart; a dependency that is off takes its users down
    r.resolve(&["aa".into(), "unknown".into()]);
    assert_eq!(st(&r, "aa").1, Some(ModuleWhy::User));
    assert_eq!(st(&r, "cc").1, Some(ModuleWhy::Dependency));
}

#[test]
fn core_and_locked_modules_have_no_switch() {
    let (mut core, mut locked) = (m("core"), m("remote"));
    core.policy = ModulePolicy::Core;
    locked.policy = ModulePolicy::Locked;
    let mut r = Registry::new(CAT, S);
    r.register(
        core,
        Binding {
            commands: &["core_"],
        },
    )
    .unwrap();
    r.register(
        locked,
        Binding {
            commands: &["remote_"],
        },
    )
    .unwrap();
    r.register(
        m("opt"),
        Binding {
            commands: &["opt_"],
        },
    )
    .unwrap();
    r.resolve(&["core".into(), "remote".into()]);
    assert_eq!(
        st(&r, "core").0,
        Available,
        "a stored value cannot turn core off"
    );
    assert_eq!(st(&r, "remote"), (Disabled, Some(ModuleWhy::Locked)));
    assert_eq!(r.set_enabled("core", false), Err(RegError::NoSwitch));
    assert_eq!(r.set_enabled("remote", true), Err(RegError::NoSwitch));
    assert_eq!(r.set_enabled("nope", true), Err(RegError::NotFound));
    assert_eq!(r.owner("opt_get"), Some("opt"));
    assert_eq!(r.owner("settings_get"), None);
    r.set_enabled("opt", false).unwrap();
    assert!(!r.usable("opt") && r.blocked("opt_get"));
    assert!(!r.blocked("settings_get") && !r.blocked("core_get"));
    r.set_enabled("opt", true).unwrap();
    assert!(r.usable("opt"));
}

#[test]
fn permissions_are_not_inherited() {
    let (mut a, mut b) = (m("aa"), m("bb"));
    a.permissions = vec![perm("aa.read", ModuleRisk::Read, ModuleConsent::None)];
    b.dependencies = vec![dep("aa", "1.0.0", false)];
    let mut r = reg(vec![a, b]);
    let own = ModuleScope::OwnData;
    assert!(r.may("aa", "aa.read", own));
    assert!(
        !r.may("aa", "aa.read", ModuleScope::Network),
        "another scope"
    );
    assert!(!r.may("bb", "aa.read", own), "a dependency gives nothing");
    assert!(!r.may("aa", "aa.write", own));
    r.set_enabled("bb", false).unwrap();
    r.set_enabled("aa", false).unwrap();
    assert!(!r.may("aa", "aa.read", own), "off = nothing");
}

#[test]
fn lifecycle_allows_only_defined_changes() {
    let mut r = reg(vec![m("aa")]);
    let no = Err(RegError::Transition);
    assert_eq!(r.set_state("aa", Active), no, "not started");
    for s in [Initializing, Ready, Active, Suspended, Ready, Failed] {
        r.set_state("aa", s).unwrap();
    }
    assert_eq!(st(&r, "aa"), (Failed, Some(ModuleWhy::Error)));
    assert!(!r.usable("aa"));
    assert_eq!(r.set_state("aa", Disabled), no, "only through the switch");
    r.set_enabled("aa", false).unwrap();
    assert_eq!(r.set_state("aa", Available), no);
    r.set_enabled("aa", true).unwrap();
    assert_eq!(st(&r, "aa"), (Available, None));
    r.set_state("aa", Disposed).unwrap();
    assert_eq!(r.set_state("aa", Available), no, "final");
}
