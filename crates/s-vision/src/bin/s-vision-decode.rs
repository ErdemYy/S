//! `s-vision-decode` — reads one image file from stdin and writes its pixels to stdout: `SVI1`, width, height (u32 LE),
//! RGBA; or `SVE1` and one error byte. Started only by S inside a Job Object (memory cap, no child processes, killed
//! with S or after a timeout). Takes no argument and no path, opens no file, uses no network.
use std::io::{Read, Write};

fn main() {
    if std::env::args_os().count() != 1 {
        std::process::exit(2);
    }
    let mut buf = Vec::new();
    if std::io::stdin()
        .take(s_vision::decode::MAX_INPUT as u64 + 1)
        .read_to_end(&mut buf)
        .is_err()
    {
        std::process::exit(3);
    }
    let r = s_vision::decode::decode(&buf);
    drop(buf);
    let mut o = std::io::stdout().lock();
    let ok = match r {
        Ok((w, h, px)) => o
            .write_all(b"SVI1")
            .and_then(|_| o.write_all(&w.to_le_bytes()))
            .and_then(|_| o.write_all(&h.to_le_bytes()))
            .and_then(|_| o.write_all(&px)),
        Err(e) => o.write_all(b"SVE1").and_then(|_| o.write_all(&[e as u8])),
    };
    if ok.and_then(|_| o.flush()).is_err() {
        std::process::exit(5);
    }
}
