//! Terminal sessions. One reader and one writer thread per session, and only while it exists.
//!
//! Output: the newest [`HISTORY`] bytes are kept for a surface that attaches again; what an attached surface has not
//! read yet is limited to [`PENDING`], after which reading stops and Windows makes the program wait. Without an
//! attached surface output keeps flowing into the history only, so a program in the background never blocks.
//!
//! Input: [`Terminals::attach`] returns a random lease and invalidates the previous one. Only the current lease can
//! read, write or resize. There is no other way to send text to a session.
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{BTreeMap, VecDeque};

pub const HISTORY: usize = 512 * 1024;
pub const PENDING: usize = 1024 * 1024;
/// one read returns at most this much
pub const READ_MAX: usize = 128 * 1024;
pub const WRITE_MAX: usize = 64 * 1024;
pub const SESSIONS_MAX: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ShellKind {
    PowerShell,
    Pwsh,
    Cmd,
    GitBash,
    Wsl,
    /// an official AI CLI the user opened for themselves; not an AI task of S
    ClaudeCli,
    CodexCli,
    /// the official `gh auth login` conversation
    GithubLogin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TermState {
    Running,
    /// asked to end; programs have a few seconds to finish
    Closing,
    Exited,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TermInfo {
    pub id: String,
    pub shell: ShellKind,
    pub title: String,
    pub project_id: Option<String>,
    pub pid: u32,
    pub started_at: f64,
    pub state: TermState,
    /// `None` while running, and when Windows did not report one
    pub exit_code: Option<i32>,
    pub cols: u16,
    pub rows: u16,
    /// a terminal window shows this session now
    pub attached: bool,
    /// programs running in this session besides the shell itself (file names)
    pub programs: Vec<String>,
    /// working set of the session's whole tree; separate from S's own memory
    pub memory_bytes: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TermAttach {
    pub lease: String,
    /// recent output to draw first
    pub replay: String,
    /// older output is no longer kept
    pub truncated: bool,
    pub info: TermInfo,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TermRead {
    pub data: String,
    /// more is waiting right now
    pub more: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TermError {
    NotFound,
    /// another surface attached since, or the lease was never valid
    Lease,
    Busy,
    Limit,
    TooLarge,
    BadSize,
    Ended,
    Spawn,
    /// programs are still running; ending them needs the user's confirmation
    StillRunning,
}

pub enum Notice {
    /// unread output became available (sent once until it is read)
    Data(String),
    /// a session started, ended, was attached or closed
    Changed,
}

/// Raw output of one session.
#[derive(Default)]
pub struct Output {
    history: VecDeque<u8>,
    dropped: bool,
    pending: VecDeque<u8>,
    attached: bool,
    announced: bool,
}

impl Output {
    /// Returns true when an attached surface should be told that there is something to read.
    pub fn push(&mut self, b: &[u8]) -> bool {
        self.history.extend(b);
        if self.history.len() > HISTORY {
            let cut = self.history.len() - HISTORY;
            self.history.drain(..cut);
            self.dropped = true;
        }
        if !self.attached {
            return false;
        }
        self.pending.extend(b);
        !std::mem::replace(&mut self.announced, true)
    }
    pub fn full(&self) -> bool {
        self.attached && self.pending.len() >= PENDING
    }
    /// The next part, cut between characters. An incomplete character at the end waits for its remaining bytes.
    pub fn read(&mut self) -> TermRead {
        let n = self.pending.len().min(READ_MAX);
        let bytes: Vec<u8> = self.pending.iter().take(n).copied().collect();
        let keep = incomplete_tail(&bytes);
        let take = bytes.len() - keep;
        self.pending.drain(..take);
        let more = self.pending.len() > keep;
        self.announced = more;
        TermRead {
            data: String::from_utf8_lossy(&bytes[..take]).into_owned(),
            more,
        }
    }
    pub fn attach(&mut self) -> (String, bool) {
        self.pending.clear();
        self.attached = true;
        self.announced = false;
        let mut h: Vec<u8> = self.history.iter().copied().collect();
        if self.dropped {
            // never start in the middle of a line, a character or an escape sequence
            let cut = h
                .iter()
                .position(|b| *b == b'\n')
                .map_or(h.len(), |i| i + 1);
            h.drain(..cut);
        }
        // a character still arriving is drawn by the next read
        let tail = incomplete_tail(&h);
        self.pending.extend(&h[h.len() - tail..]);
        h.truncate(h.len() - tail);
        (String::from_utf8_lossy(&h).into_owned(), self.dropped)
    }
    pub fn detach(&mut self) {
        self.attached = false;
        self.pending = VecDeque::new();
    }
}

/// Bytes at the end of `b` that are the start of an unfinished UTF-8 character (0–3).
fn incomplete_tail(b: &[u8]) -> usize {
    for back in 1..=b.len().min(3) {
        let c = b[b.len() - back];
        if c & 0xC0 == 0x80 {
            continue;
        }
        let need = match c {
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF4 => 4,
            _ => 1,
        };
        return if need > back { back } else { 0 };
    }
    0
}

pub fn valid_size(cols: u16, rows: u16) -> bool {
    (2..=1000).contains(&cols) && (1..=500).contains(&rows)
}

/// A tab title: one short line of visible text.
pub fn clean_title(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(60)
        .collect::<String>()
        .trim()
        .to_owned()
}

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use super::*;
    use crate::spawn::{self, Child, Pty, Spec};
    use s_security::confirm::random_hex;
    use std::io::{Read, Write};
    use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard};
    use std::time::{Duration, Instant, SystemTime};

    /// time console programs get to end after the pseudoconsole closed
    const GRACE: Duration = Duration::from_secs(6);

    struct Meta {
        title: String,
        state: TermState,
        exit_code: Option<i32>,
        cols: u16,
        rows: u16,
        lease: Option<String>,
    }

    struct Session {
        id: String,
        shell: ShellKind,
        project_id: Option<String>,
        started_at: f64,
        child: Child,
        pty: Pty,
        out: Mutex<Output>,
        room: Condvar,
        input: Mutex<Option<SyncSender<Vec<u8>>>>,
        meta: Mutex<Meta>,
    }

    fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|e| e.into_inner())
    }

    impl Session {
        fn info(&self) -> TermInfo {
            let m = lock(&self.meta);
            let live = m.state != TermState::Exited;
            let mut programs = if live { self.child.programs() } else { vec![] };
            if !programs.is_empty() && m.state == TermState::Running {
                // the first entry is the program the session was started with
                programs.remove(0);
            }
            TermInfo {
                id: self.id.clone(),
                shell: self.shell,
                title: m.title.clone(),
                project_id: self.project_id.clone(),
                pid: self.child.pid,
                started_at: self.started_at,
                state: m.state,
                exit_code: m.exit_code,
                cols: m.cols,
                rows: m.rows,
                attached: m.lease.is_some(),
                programs,
                memory_bytes: live.then(|| self.child.memory() as f64),
            }
        }
        fn holds(&self, lease: &str) -> Result<(), TermError> {
            if lock(&self.meta).lease.as_deref() == Some(lease) {
                Ok(())
            } else {
                Err(TermError::Lease)
            }
        }
    }

    pub type Notify = Arc<dyn Fn(Notice) + Send + Sync>;

    pub struct Open {
        pub shell: ShellKind,
        pub title: String,
        pub project_id: Option<String>,
        pub spec: Spec,
        pub cols: u16,
        pub rows: u16,
    }

    pub struct Terminals {
        map: Mutex<BTreeMap<String, Arc<Session>>>,
        notify: Notify,
    }

    impl Terminals {
        /// Starts nothing: no thread, no process, no allocation beyond an empty map.
        pub fn new(notify: Notify) -> Self {
            Self {
                map: Mutex::new(BTreeMap::new()),
                notify,
            }
        }
        fn get(&self, id: &str) -> Result<Arc<Session>, TermError> {
            lock(&self.map).get(id).cloned().ok_or(TermError::NotFound)
        }
        pub fn list(&self) -> Vec<TermInfo> {
            let all: Vec<_> = lock(&self.map).values().cloned().collect();
            let mut v: Vec<_> = all.iter().map(|s| s.info()).collect();
            v.sort_by(|a, b| a.started_at.total_cmp(&b.started_at));
            v
        }
        /// (session, project, process ids) of every session whose program has not ended
        pub fn trees(&self) -> Vec<(String, Option<String>, Vec<u32>)> {
            let all: Vec<_> = lock(&self.map).values().cloned().collect();
            all.iter()
                .filter(|s| lock(&s.meta).state != TermState::Exited)
                .map(|s| (s.id.clone(), s.project_id.clone(), s.child.job.pids()))
                .collect()
        }
        /// Sessions whose program has not ended.
        pub fn running(&self) -> usize {
            lock(&self.map)
                .values()
                .filter(|s| lock(&s.meta).state != TermState::Exited)
                .count()
        }

        pub fn open(&self, o: Open) -> Result<TermInfo, TermError> {
            if !valid_size(o.cols, o.rows) {
                return Err(TermError::BadSize);
            }
            let mut map = lock(&self.map);
            if map.len() >= SESSIONS_MAX {
                return Err(TermError::Limit);
            }
            let p = spawn::on_pty(&o.spec, o.cols, o.rows).map_err(|_| TermError::Spawn)?;
            let (tx, rx) = sync_channel::<Vec<u8>>(64);
            let s = Arc::new(Session {
                id: format!("tm{}", random_hex(8)),
                shell: o.shell,
                project_id: o.project_id,
                started_at: SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .map_or(0.0, |d| d.as_millis() as f64),
                child: p.child,
                pty: p.pty,
                out: Mutex::new(Output::default()),
                room: Condvar::new(),
                input: Mutex::new(Some(tx)),
                meta: Mutex::new(Meta {
                    title: clean_title(&o.title),
                    state: TermState::Running,
                    exit_code: None,
                    cols: o.cols,
                    rows: o.rows,
                    lease: None,
                }),
            });
            let (mut output, mut input) = (p.output, p.input);
            let th = |name: &str| std::thread::Builder::new().name(name.into());
            let (r, n) = (s.clone(), self.notify.clone());
            let reader = th("s-term-read").spawn(move || {
                let mut b = [0u8; 16 * 1024];
                while let Ok(k) = output.read(&mut b) {
                    if k == 0 {
                        break;
                    }
                    let mut g = lock(&r.out);
                    // an ending program is always drained, so that closing can never wait for a surface
                    while g.full() && lock(&r.meta).state == TermState::Running {
                        g = r
                            .room
                            .wait_timeout(g, Duration::from_millis(500))
                            .unwrap_or_else(|e| e.into_inner())
                            .0;
                    }
                    let tell = g.push(&b[..k]);
                    drop(g);
                    if tell {
                        n(Notice::Data(r.id.clone()));
                    }
                }
            });
            let writer = th("s-term-write").spawn(move || {
                while let Ok(b) = rx.recv() {
                    if input.write_all(&b).is_err() {
                        break;
                    }
                }
            });
            let (w, n) = (s.clone(), self.notify.clone());
            let waiter = th("s-term-wait").spawn(move || {
                let code = w.child.wait(u32::MAX);
                // the program the tab was opened for ended: end the console, then read what is left
                lock(&w.meta).state = TermState::Closing;
                w.room.notify_all();
                *lock(&w.input) = None;
                w.pty.close();
                if let Ok(r) = reader {
                    let _ = r.join();
                }
                let mut m = lock(&w.meta);
                m.state = TermState::Exited;
                m.exit_code = code;
                drop(m);
                n(Notice::Changed);
            });
            if writer.is_err() || waiter.is_err() {
                s.child.job.terminate();
                return Err(TermError::Spawn);
            }
            let info = s.info();
            map.insert(s.id.clone(), s);
            drop(map);
            (self.notify)(Notice::Changed);
            Ok(info)
        }

        pub fn attach(&self, id: &str) -> Result<TermAttach, TermError> {
            let s = self.get(id)?;
            let lease = random_hex(16);
            lock(&s.meta).lease = Some(lease.clone());
            let (replay, truncated) = lock(&s.out).attach();
            s.room.notify_all();
            Ok(TermAttach {
                lease,
                replay,
                truncated,
                info: s.info(),
            })
        }
        pub fn detach(&self, id: &str, lease: &str) -> Result<(), TermError> {
            let s = self.get(id)?;
            s.holds(lease)?;
            self.drop_lease(&s);
            Ok(())
        }
        fn drop_lease(&self, s: &Session) {
            lock(&s.meta).lease = None;
            lock(&s.out).detach();
            s.room.notify_all();
        }
        /// The terminal window is gone: nothing can read or write until a surface attaches again.
        pub fn detach_all(&self) {
            let all: Vec<_> = lock(&self.map).values().cloned().collect();
            all.iter().for_each(|s| self.drop_lease(s));
        }
        pub fn read(&self, id: &str, lease: &str) -> Result<TermRead, TermError> {
            let s = self.get(id)?;
            s.holds(lease)?;
            let r = lock(&s.out).read();
            s.room.notify_all();
            Ok(r)
        }
        pub fn write(&self, id: &str, lease: &str, data: &str) -> Result<(), TermError> {
            let s = self.get(id)?;
            s.holds(lease)?;
            if data.len() > WRITE_MAX {
                return Err(TermError::TooLarge);
            }
            match lock(&s.input).as_ref() {
                None => Err(TermError::Ended),
                Some(tx) => tx.try_send(data.as_bytes().to_vec()).map_err(|e| match e {
                    TrySendError::Full(_) => TermError::Busy,
                    TrySendError::Disconnected(_) => TermError::Ended,
                }),
            }
        }
        pub fn resize(&self, id: &str, lease: &str, c: u16, r: u16) -> Result<(), TermError> {
            let s = self.get(id)?;
            s.holds(lease)?;
            if !valid_size(c, r) {
                return Err(TermError::BadSize);
            }
            if s.pty.resize(c, r) {
                let mut m = lock(&s.meta);
                (m.cols, m.rows) = (c, r);
            }
            Ok(())
        }
        pub fn rename(&self, id: &str, title: &str) -> Result<(), TermError> {
            let s = self.get(id)?;
            let t = clean_title(title);
            if !t.is_empty() {
                lock(&s.meta).title = t;
                (self.notify)(Notice::Changed);
            }
            Ok(())
        }

        /// End a session and forget it. Programs get the normal "console is closing" signal and a few seconds. If
        /// something of the tree is left: `force` ends exactly that tree. Otherwise a program with a window (an editor
        /// started from the prompt) stays open, and the call reports `StillRunning` when the shell did not end or a
        /// background program without any window is left. Blocks up to the grace period.
        pub fn close(&self, id: &str, force: bool) -> Result<(), TermError> {
            let s = self.get(id)?;
            {
                let mut m = lock(&s.meta);
                if m.state == TermState::Running {
                    m.state = TermState::Closing;
                }
            }
            s.room.notify_all();
            *lock(&s.input) = None;
            s.pty.close();
            if force {
                // the confirmed way: a short moment for the normal end, then the tree S started
                if s.child.wait(1500).is_none() || !s.child.job.pids().is_empty() {
                    s.child.job.terminate();
                }
            }
            if s.child.wait(GRACE.as_millis() as u32).is_none() || s.child.leftover(1500) {
                return Err(TermError::StillRunning);
            }
            lock(&self.map).remove(id);
            (self.notify)(Notice::Changed);
            Ok(())
        }

        #[cfg(test)]
        #[allow(clippy::type_complexity)]
        pub(super) fn probe(&self, id: &str) -> (Box<dyn Fn() -> bool>, Box<dyn Fn() -> Vec<u32>>) {
            let (a, b) = (self.get(id).unwrap(), self.get(id).unwrap());
            (
                Box::new(move || lock(&a.out).full()),
                Box::new(move || b.child.job.pids()),
            )
        }

        /// S is quitting: every console is closed, what is left after the grace time is ended (window programs stay).
        pub fn shutdown(&self) {
            let all: Vec<_> = std::mem::take(&mut *lock(&self.map))
                .into_values()
                .collect();
            for s in &all {
                lock(&s.meta).state = TermState::Closing;
                s.room.notify_all();
                s.pty.close();
            }
            let t = Instant::now();
            for s in &all {
                let left = Duration::from_secs(3).saturating_sub(t.elapsed());
                if s.child.wait(left.as_millis() as u32).is_none() || s.child.leftover(300) {
                    s.child.job.terminate();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_are_never_split_between_reads() {
        let mut o = Output::default();
        o.attach();
        let text = "ğüşiöç €𝄞";
        let (a, b) = text.as_bytes().split_at(text.len() - 2);
        assert!(o.push(a), "first data is announced");
        let one = o.read();
        assert!(one.data.ends_with('€') && !one.more);
        assert!(o.push(b), "announced again after it was read");
        assert_eq!(format!("{}{}", one.data, o.read().data), text);
        // a byte that can never become a character does not stop the stream
        o.push(&[0xff, b'x']);
        assert_eq!(o.read().data, "\u{fffd}x");
    }

    #[test]
    fn memory_is_bounded_attached_or_not() {
        let mut o = Output::default();
        let chunk = [b"0123456789abcde".as_slice(), b"\n"].concat().repeat(1024);
        for _ in 0..200 {
            assert!(!o.push(&chunk), "nobody is attached");
        }
        assert!(o.history.len() <= HISTORY && o.pending.is_empty() && !o.full());
        let (replay, cut) = o.attach();
        assert!(cut && replay.starts_with("0123") && replay.len() <= HISTORY);
        while !o.full() {
            o.push(&chunk);
        }
        assert!(
            o.pending.len() <= PENDING + chunk.len(),
            "the reader stops here"
        );
        let r = o.read();
        assert!(r.more && r.data.len() <= READ_MAX);
        o.detach();
        assert!(o.pending.is_empty() && !o.full());
    }

    #[test]
    fn sizes_and_titles() {
        assert!(
            valid_size(80, 24) && !valid_size(0, 24) && !valid_size(80, 0) && !valid_size(5000, 24)
        );
        assert_eq!(clean_title(" a\u{1b}]0;x\u{7}b\n "), "a]0;xb");
    }

    #[cfg(windows)]
    mod real {
        use super::*;
        use crate::spawn::Spec;
        use std::path::PathBuf;
        use std::sync::Arc;
        use std::time::{Duration, Instant};

        fn sys(p: &str) -> PathBuf {
            PathBuf::from(std::env::var("SystemRoot").unwrap())
                .join("System32")
                .join(p)
        }
        fn open(t: &Terminals, exe: PathBuf, args: &[&str]) -> TermInfo {
            t.open(Open {
                shell: ShellKind::Cmd,
                title: "test".into(),
                project_id: None,
                spec: Spec {
                    exe,
                    args: args.iter().map(Into::into).collect(),
                    cwd: std::env::temp_dir(),
                    env: vec![("S_TERM_PROBE".into(), Some("ok".into()))],
                },
                cols: 100,
                rows: 30,
            })
            .unwrap()
        }
        fn until(t: &Terminals, id: &str, lease: &str, want: &str, all: &mut String) -> bool {
            let end = Instant::now() + Duration::from_secs(15);
            while Instant::now() < end {
                if let Ok(r) = t.read(id, lease) {
                    all.push_str(&r.data);
                }
                if all.contains(want) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            false
        }

        #[test]
        fn interactive_shell_unicode_resize_ctrl_c_lease_and_exit_code() {
            let t = Terminals::new(Arc::new(|_| {}));
            let i = open(&t, sys("cmd.exe"), &["/D", "/Q"]);
            let a = t.attach(&i.id).unwrap();
            let mut s = a.replay.clone();
            assert!(until(&t, &i.id, &a.lease, ">", &mut s), "{s:?}");
            let w = |x: &str| t.write(&i.id, &a.lease, x).unwrap();
            w("echo [%S_TERM_PROBE%] \u{11f}\u{fc}\u{15f}\r");
            assert!(
                until(&t, &i.id, &a.lease, "[ok] \u{11f}\u{fc}\u{15f}", &mut s),
                "{s:?}"
            );
            // the program sees the new size
            t.resize(&i.id, &a.lease, 77, 20).unwrap();
            w("mode con\r");
            assert!(until(&t, &i.id, &a.lease, "77", &mut s), "{s:?}");
            // Ctrl+C reaches a running child, the shell stays
            w("ping -n 60 127.0.0.1\r");
            assert!(until(&t, &i.id, &a.lease, "TTL=", &mut s));
            assert!(
                t.list()[0]
                    .programs
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case("ping.exe"))
            );
            s.clear();
            w("\u{3}");
            assert!(until(&t, &i.id, &a.lease, ">", &mut s), "{s:?}");
            // a second surface takes over; the old lease is worthless
            let b = t.attach(&i.id).unwrap();
            assert!(b.replay.contains("[ok]"));
            assert_eq!(t.write(&i.id, &a.lease, "x"), Err(TermError::Lease));
            assert_eq!(t.write(&i.id, "", "x"), Err(TermError::Lease));
            assert!(t.read(&i.id, &a.lease).is_err());
            t.write(&i.id, &b.lease, "exit 7\r").unwrap();
            let end = Instant::now() + Duration::from_secs(10);
            while t.list()[0].state != TermState::Exited && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(30));
            }
            let l = t.list().remove(0);
            assert_eq!((l.state, l.exit_code), (TermState::Exited, Some(7)));
            assert_eq!(t.write(&i.id, &b.lease, "x"), Err(TermError::Ended));
            t.close(&i.id, false).unwrap();
            assert!(t.list().is_empty());
        }

        #[test]
        fn closing_ends_console_children_and_unread_output_never_blocks() {
            let t = Terminals::new(Arc::new(|_| {}));
            let i = open(&t, sys("cmd.exe"), &["/D", "/Q"]);
            let a = t.attach(&i.id).unwrap();
            // endless output nobody reads: bounded, and closing still works
            t.write(&i.id, &a.lease, "for /L %i in (1,1,9999999) do @echo line %i aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r").unwrap();
            let s = t.get_for_test(&i.id);
            let end = Instant::now() + Duration::from_secs(20);
            while !s() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(50));
            }
            assert!(s(), "pending output reached its limit");
            let t0 = Instant::now();
            t.close(&i.id, false).unwrap();
            assert!(t0.elapsed() < Duration::from_secs(8));
            // a child of the shell does not survive the console
            let i = open(&t, sys("cmd.exe"), &["/D", "/Q"]);
            let a = t.attach(&i.id).unwrap();
            t.write(&i.id, &a.lease, "ping -n 300 127.0.0.1\r").unwrap();
            let mut x = String::new();
            assert!(until(&t, &i.id, &a.lease, "TTL=", &mut x));
            let left = t.job_for_test(&i.id);
            t.close(&i.id, false).unwrap();
            std::thread::sleep(Duration::from_millis(300));
            assert!(left().is_empty(), "no orphan");
            // a background program without a window is not forgotten: it needs the confirmed way
            let i = open(&t, sys("cmd.exe"), &["/D", "/Q"]);
            let a = t.attach(&i.id).unwrap();
            t.write(
                &i.id,
                &a.lease,
                "powershell -NoProfile -Command \"Start-Process ping '-n 300 127.0.0.1' -WindowStyle Hidden\" & echo rea^dy\r",
            )
            .unwrap();
            let mut x = String::new();
            assert!(until(&t, &i.id, &a.lease, "ready", &mut x));
            let left = t.job_for_test(&i.id);
            assert_eq!(t.close(&i.id, false), Err(TermError::StillRunning));
            assert!(!left().is_empty());
            t.close(&i.id, true).unwrap();
            assert!(left().is_empty() && t.list().is_empty());
        }

        impl Terminals {
            fn get_for_test(&self, id: &str) -> Box<dyn Fn() -> bool> {
                self.probe(id).0
            }
            fn job_for_test(&self, id: &str) -> Box<dyn Fn() -> Vec<u32>> {
                self.probe(id).1
            }
        }
    }
}
