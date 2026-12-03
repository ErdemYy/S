//! `s-knowledge-parse <pdf|docx|pptx|xlsx>` — reads one document from stdin (≤ 64 MiB) and writes one JSON object
//! (`s_knowledge_parse::Output`) to stdout. Started only by S, inside a Job Object (memory cap, no child processes,
//! killed with S or after a timeout). Takes no path, opens no file, uses no network, prints nothing else.
use s_knowledge_parse::{Kind, MAX_INPUT_BYTES, Output, parse};
use std::io::{Read, Write};

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(k), None) = (args.next(), args.next()) else {
        std::process::exit(2);
    };
    let Some(kind) = Kind::parse(&k) else {
        std::process::exit(2);
    };
    let mut buf = Vec::new();
    if std::io::stdin()
        .take(MAX_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .is_err()
    {
        std::process::exit(3);
    }
    let out: Output = parse(kind, &buf);
    drop(buf);
    let Ok(json) = serde_json::to_vec(&out) else {
        std::process::exit(4);
    };
    let mut so = std::io::stdout().lock();
    if so.write_all(&json).is_err() || so.flush().is_err() {
        std::process::exit(5);
    }
}
