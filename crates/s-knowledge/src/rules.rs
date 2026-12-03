//! Discovery rules: which files are documents, which folders are never entered, which names and contents look
//! sensitive. The extension allowlist is the first barrier (source code, keys, databases, archives and executables
//! are never read); folder exclusions, sensitive names and a content check after extraction are additional layers —
//! no single list is relied on.
use crate::model::{DocCategory, DocKind};

/// Documents whose text S extracts.
pub fn kind_of(ext: &str) -> Option<DocKind> {
    Some(match ext {
        "md" | "markdown" | "mdown" | "mkd" => DocKind::Markdown,
        "txt" | "text" | "rst" | "adoc" | "asciidoc" | "org" => DocKind::Text,
        "pdf" => DocKind::Pdf,
        "docx" => DocKind::Docx,
        "pptx" => DocKind::Pptx,
        "xlsx" => DocKind::Xlsx,
        // listed with metadata only: legacy binary Office, macro-enabled Office (never opened by S),
        // OpenDocument, RTF and e-books (".key" is never read: it is also a private-key extension)
        "doc" | "ppt" | "xls" | "docm" | "pptm" | "xlsm" | "dotx" | "dotm" | "potx" | "xltx"
        | "odt" | "odp" | "ods" | "rtf" | "epub" => DocKind::Other,
        _ => return None,
    })
}

/// Folders never entered (any scope). Hidden (dot) folders are skipped as a whole by the walker.
pub fn excluded_dir(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with('.')
        || n.starts_with('$')
        || matches!(
            n.as_str(),
            "node_modules"
                | "target"
                | "venv"
                | "env"
                | "__pycache__"
                | "site-packages"
                | "dist"
                | "build"
                | "out"
                | "bin"
                | "obj"
                | "coverage"
                | "deriveddata"
                | "deriveddatacache"
                | "intermediate"
                | "binaries"
                | "pods"
                | "vendor"
                | "bower_components"
                | "jspm_packages"
                | "system volume information"
                | "appdata"
                | "graphify-out"
        )
}

/// Unity folders, skipped only inside a Unity project (a `ProjectSettings` sibling).
pub fn unity_generated(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "library" | "temp" | "logs" | "obj" | "userSettings"
    ) || name.eq_ignore_ascii_case("usersettings")
}

/// File names that are never read even with a document extension (credentials, keys, secrets, sessions).
pub fn sensitive_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    let stem = n.rsplit_once('.').map(|x| x.0).unwrap_or(&n);
    n.starts_with(".env")
        || n.starts_with("id_rsa")
        || n.starts_with("id_ed25519")
        || n.starts_with("id_ecdsa")
        || [
            "secret",
            "credential",
            "password",
            "passwd",
            "parola",
            "sifre",
            "şifre",
            "token",
            "apikey",
            "api_key",
            "api-key",
            "private_key",
            "privatekey",
            "private-key",
            "recovery",
            "seed_phrase",
            "seedphrase",
            "wallet",
            "cookies",
            "session",
            "2fa",
            "backup_codes",
            "backup-codes",
        ]
        .iter()
        .any(|k| stem.contains(k))
}

/// Content check after extraction: private keys, common token formats and assignments that look like
/// credentials. A hit means the document is **not indexed and nothing of it is stored** (state `sensitive`).
pub fn looks_sensitive(text: &str) -> bool {
    if text.contains("-----BEGIN") && text.contains("PRIVATE KEY") {
        return true;
    }
    let bytes = text.as_bytes();
    let has = |prefix: &str, min_tail: usize, ok: fn(u8) -> bool| -> bool {
        let mut from = 0;
        while let Some(p) = text[from..].find(prefix) {
            let start = from + p;
            let before_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
            let tail = bytes[start + prefix.len()..]
                .iter()
                .take_while(|b| ok(**b))
                .count();
            if before_ok && tail >= min_tail {
                return true;
            }
            from = start + prefix.len();
        }
        false
    };
    let tok = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let upper = |b: u8| b.is_ascii_uppercase() || b.is_ascii_digit();
    if has("AKIA", 16, upper)
        || has("ASIA", 16, upper)
        || has("ghp_", 30, tok)
        || has("gho_", 30, tok)
        || has("ghs_", 30, tok)
        || has("github_pat_", 30, tok)
        || has("glpat-", 20, tok)
        || has("xoxb-", 20, tok)
        || has("xoxp-", 20, tok)
        || has("sk-ant-", 20, tok)
        || has("sk-proj-", 20, tok)
        || has("sk_live_", 20, tok)
        || has("AIza", 35, tok)
        || has("npm_", 30, tok)
    {
        return true;
    }
    // `password = something` / `api_key: something` style assignments (folded, ASCII keys)
    let lower = text.to_ascii_lowercase();
    for key in [
        "password",
        "passwd",
        "secret_key",
        "client_secret",
        "api_key",
        "apikey",
        "access_token",
        "auth_token",
    ] {
        let mut from = 0;
        while let Some(p) = lower[from..].find(key) {
            let at = from + p + key.len();
            let rest = &lower.as_bytes()[at..];
            let mut i = 0;
            while i < rest.len() && (rest[i] == b' ' || rest[i] == b'"' || rest[i] == b'\'') {
                i += 1;
            }
            if i < rest.len() && (rest[i] == b'=' || rest[i] == b':') {
                i += 1;
                while i < rest.len() && (rest[i] == b' ' || rest[i] == b'"' || rest[i] == b'\'') {
                    i += 1;
                }
                let val = rest[i..]
                    .iter()
                    .take_while(|b| !b.is_ascii_whitespace() && **b != b'"' && **b != b'\'')
                    .count();
                let v = &lower[at + i..at + i + val];
                let placeholder = v.is_empty()
                    || v.starts_with('<')
                    || v.starts_with('$')
                    || v.starts_with('{')
                    || v.starts_with('*')
                    || v.contains("xxx")
                    || v.contains("example")
                    || v.contains("your")
                    || v.contains("redacted")
                    || v.contains("changeme");
                if val >= 8 && !placeholder {
                    return true;
                }
            }
            from = at;
        }
    }
    false
}

/// Category from the path inside the source.
pub fn category(rel: &str, name: &str) -> DocCategory {
    let n = name.to_ascii_lowercase();
    let parts: Vec<String> = rel
        .split(['/', '\\'])
        .map(|p| p.to_ascii_lowercase())
        .collect();
    let dirs = &parts[..parts.len().saturating_sub(1)];
    if n.starts_with("readme") {
        return DocCategory::Readme;
    }
    let numbered =
        n.len() > 5 && n.as_bytes()[..4].iter().all(u8::is_ascii_digit) && n.as_bytes()[4] == b'-';
    if dirs.iter().any(|d| {
        matches!(
            d.as_str(),
            "adr" | "adrs" | "decisions" | "decision-records"
        )
    }) || (numbered && n.contains("adr"))
    {
        return DocCategory::Adr;
    }
    if dirs
        .iter()
        .any(|d| matches!(d.as_str(), "reports" | "report" | "raporlar"))
    {
        return DocCategory::Report;
    }
    if n.contains("architecture") || n.contains("mimari") {
        return DocCategory::Architecture;
    }
    DocCategory::Document
}

/// Top-level folders a `projectDocs` scope enters.
pub const PROJECT_DOC_DIRS: &[&str] = &[
    "docs",
    "doc",
    "documentation",
    "adr",
    "adrs",
    "decisions",
    "design",
    "reports",
    "notes",
    "wiki",
    "rfcs",
];

/// Whether a top-level entry is inside a `projectDocs` scope (files: README/CHANGELOG/… and top-level Markdown).
pub fn project_docs_top(name: &str, is_dir: bool) -> bool {
    let n = name.to_ascii_lowercase();
    if is_dir {
        return PROJECT_DOC_DIRS.contains(&n.as_str());
    }
    let ext = n.rsplit_once('.').map(|x| x.1).unwrap_or("");
    matches!(kind_of(ext), Some(DocKind::Markdown))
        || [
            "readme",
            "changelog",
            "architecture",
            "contributing",
            "security",
            "notice",
        ]
        .iter()
        .any(|p| n.starts_with(p))
}

/// Plain path components after the drive (`C:\Users\x` -> `["users", "x"]`), lower case.
fn parts(path: &std::path::Path) -> Vec<String> {
    path.components()
        .filter(|c| matches!(c, std::path::Component::Normal(_)))
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

/// Very broad personal folders: allowed only when the user picks them explicitly, shown with a warning.
pub fn broad_folder(path: &std::path::Path) -> bool {
    let p = parts(path);
    let Some(name) = p.last() else { return true };
    name.starts_with("onedrive")
        || (p.len() <= 3
            && matches!(
                name.as_str(),
                "documents" | "desktop" | "downloads" | "belgeler" | "masaüstü" | "indirilenler"
            ))
}

/// Folders that can never be a source: a drive or share root (whole-disk indexing would be a crawler), the
/// profile root, Windows, program folders and AppData.
pub fn forbidden_root(path: &std::path::Path) -> bool {
    let p = parts(path);
    if p.is_empty() {
        return true;
    }
    let users_root = p.len() <= 2 && p.first().is_some_and(|c| c == "users");
    users_root
        || p.iter().any(|c| c == "appdata")
        || p.first().is_some_and(|c| {
            matches!(
                c.as_str(),
                "windows"
                    | "program files"
                    | "program files (x86)"
                    | "programdata"
                    | "$recycle.bin"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn only_document_extensions_are_read() {
        for e in [
            "rs", "ts", "js", "py", "env", "pem", "key", "exe", "dll", "zip", "db", "sqlite",
            "json", "log",
        ] {
            assert!(kind_of(e).is_none(), "{e}");
        }
        assert_eq!(kind_of("md"), Some(DocKind::Markdown));
        assert_eq!(
            kind_of("docm"),
            Some(DocKind::Other),
            "macro files: metadata only"
        );
    }

    #[test]
    fn excluded_folders_and_names() {
        for d in [
            ".git",
            "node_modules",
            "target",
            ".venv",
            "venv",
            "dist",
            "build",
            ".ssh",
            "$RECYCLE.BIN",
        ] {
            assert!(excluded_dir(d), "{d}");
        }
        assert!(!excluded_dir("docs"));
        assert!(unity_generated("Library") && unity_generated("UserSettings"));
        for n in [
            ".env",
            ".env.local",
            "secrets.md",
            "Credentials.txt",
            "my-passwords.txt",
            "api_key.txt",
            "id_rsa.txt",
            "şifreler.txt",
        ] {
            assert!(sensitive_name(n), "{n}");
        }
        assert!(!sensitive_name("README.md") && !sensitive_name("mimari.md"));
    }

    #[test]
    fn content_check_finds_keys_and_assignments() {
        // marker split so repository secret scanners do not flag the synthetic input
        assert!(looks_sensitive(&format!(
            "x\n-----BEGIN OPENSSH {}-----\nabc",
            ["PRIVATE", "KEY"].join(" ")
        )));
        assert!(looks_sensitive("aws AKIAABCDEFGHIJKLMNOP here"));
        assert!(looks_sensitive(&format!("token ghp_{}", "a".repeat(36))));
        assert!(looks_sensitive("db_password = hunter2hunter2"));
        assert!(looks_sensitive("api_key: \"Zx81kLmn0pQ\""));
        assert!(!looks_sensitive("password = <your password>"));
        assert!(!looks_sensitive(
            "Set PASSWORD=${DB_PASS} in the environment."
        ));
        assert!(!looks_sensitive(
            "Parola politikası: en az 12 karakter. The password must be long."
        ));
        assert!(!looks_sensitive("ASIA is a continent; AKIA is short."));
    }

    #[test]
    fn categories_scopes_and_roots() {
        assert_eq!(
            category("docs/adr/0001-x.md", "0001-x.md"),
            DocCategory::Adr
        );
        assert_eq!(category("README.md", "README.md"), DocCategory::Readme);
        assert_eq!(
            category("docs/reports/PHASE_01.md", "PHASE_01.md"),
            DocCategory::Report
        );
        assert_eq!(
            category("docs/ARCHITECTURE.md", "ARCHITECTURE.md"),
            DocCategory::Architecture
        );
        assert_eq!(category("notes/a.md", "a.md"), DocCategory::Document);
        assert!(project_docs_top("docs", true) && !project_docs_top("src", true));
        assert!(project_docs_top("CHANGELOG", false) && project_docs_top("notes.md", false));
        assert!(!project_docs_top("main.rs", false));
        assert!(broad_folder(Path::new(r"C:\Users\x\Documents")));
        assert!(!broad_folder(Path::new(r"C:\Users\x\Documents\Proje")));
        assert!(forbidden_root(Path::new(r"C:\Users\x")));
        assert!(forbidden_root(Path::new(r"C:\Users\x\AppData\Local\y")));
        assert!(forbidden_root(Path::new(r"C:\Program Files\x")));
        assert!(!forbidden_root(Path::new(r"C:\Proje\S")));
        assert!(forbidden_root(Path::new(r"C:\")));
        assert!(forbidden_root(Path::new(r"D:\")));
        assert!(forbidden_root(Path::new(r"\\server\share\")));
    }
}
