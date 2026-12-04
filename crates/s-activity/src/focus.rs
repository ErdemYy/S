//! Native Focus engine: one session at a time, validated transitions, durations from the monotonic clock.
//!
//! Time rules (docs/SECURITY_MODEL §22, PHASE_10_REPORT):
//! - Work and break time only grow while S observes them: each tick adds the monotonic delta since the previous
//!   tick. A delta larger than `GAP_MS` (sleep, hibernation, a frozen process) is **not** counted: the running
//!   segment ends at the last observation, a `gap` interval is recorded and the session is paused (`suspend`)
//!   — the user decides whether to resume. A break that was interrupted this way simply ends.
//! - Wall-clock timestamps are derived from the segment start plus monotonic time, and never go backwards within a
//!   session, so changing the system time or a DST switch neither stretches nor shrinks a session.
//! - Closing S ends an open session as `interrupted` at its last observation; after a crash the next start does the
//!   same from the last persisted observation (at most `PERSIST_MS` is lost — under-, never over-counted).
//! - The UI never decides timing: it shows `FocusStatus` and interpolates between two statuses for display only.
use crate::clock::Clock;
use crate::model::*;
use s_persistence::Db;
use s_persistence::activity::{FocusRow, IntervalRow};
use std::sync::{Arc, Mutex};

/// A gap between two observations above this is unobserved time (the ticker runs every second while counting).
pub const GAP_MS: u64 = 30_000;
/// How often a counting session is written to the database.
pub const PERSIST_MS: u64 = 15_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Started,
    Paused,
    Resumed,
    Completed,
    Cancelled,
    Interrupted,
    BreakStarted,
    BreakEnded,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusSignal {
    pub kind: Signal,
    pub session_id: String,
    pub project_id: Option<String>,
    pub plan_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusError {
    /// a session is already running or paused
    Busy,
    /// the requested transition is not valid in the current state
    State,
    Invalid(&'static str),
    NotFound,
    Storage,
}

type Listener = Box<dyn Fn(&FocusSignal) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Work,
    Break,
}

#[derive(Debug, Clone)]
struct Seg {
    seq: i64,
    start_wall: i64,
    start_mono: u64,
}

#[derive(Debug, Clone)]
struct Cur {
    id: String,
    mode: Mode,
    project_id: Option<String>,
    workspace_id: Option<String>,
    plan_id: Option<String>,
    planned_ms: Option<i64>,
    break_planned_ms: i64,
    started_at: i64,
    ended_at: Option<i64>,
    active_ms: i64,
    break_ms: i64,
    note: String,
    phase: Phase,
    /// Running | Paused | Break | Completed (work done, break not decided yet)
    state: FocusState,
    seg: Option<Seg>,
    pause: Option<i64>,
    pause_reason: Option<String>,
    pauses: u32,
    seq: i64,
    last_mono: u64,
    /// wall timestamps inside a session never go backwards
    floor_wall: i64,
    last_persist: u64,
}

struct Inner {
    cur: Option<Cur>,
    /// last terminal outcome (Cancelled / Interrupted / Completed after the break decision) for the status line
    outcome: Option<(FocusState, String)>,
}

pub struct FocusEngine {
    db: Option<Arc<Db>>,
    clock: Arc<dyn Clock>,
    inner: Mutex<Inner>,
    listener: Mutex<Option<Listener>>,
}

fn row_state(c: &Cur) -> &'static str {
    match c.state {
        FocusState::Running => "running",
        FocusState::Paused => "paused",
        _ => "completed",
    }
}

impl FocusEngine {
    /// Opens the engine and closes any session S left open last time (crash or kill) as `interrupted`.
    pub fn new(db: Option<Arc<Db>>, clock: Arc<dyn Clock>) -> Arc<Self> {
        let mut outcome = None;
        if let Some(db) = db.as_deref()
            && let Ok(open) = db.focus_open()
        {
            for mut r in open {
                let end = r.last_seen.max(r.started_at);
                let _ = db.focus_close_intervals(&r.id, end);
                // a break in progress belongs to a completed work block; only an open work block is interrupted
                if r.state != "break" {
                    r.state = "interrupted".into();
                }
                if r.ended_at.is_none() {
                    r.ended_at = Some(end);
                }
                let _ = db.focus_put(&r);
                if r.state == "interrupted" {
                    outcome = Some((FocusState::Interrupted, r.id.clone()));
                }
            }
        }
        Arc::new(Self {
            db,
            clock,
            inner: Mutex::new(Inner { cur: None, outcome }),
            listener: Mutex::new(None),
        })
    }

    pub fn on_signal(&self, l: Listener) {
        *self.listener.lock().unwrap_or_else(|p| p.into_inner()) = Some(l);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn emit(&self, sigs: Vec<FocusSignal>) {
        if sigs.is_empty() {
            return;
        }
        if let Some(l) = self
            .listener
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
        {
            for s in &sigs {
                l(s);
            }
        }
    }

    fn sig(c: &Cur, kind: Signal) -> FocusSignal {
        FocusSignal {
            kind,
            session_id: c.id.clone(),
            project_id: c.project_id.clone(),
            plan_id: c.plan_id.clone(),
        }
    }

    // ── persistence helpers ──
    fn put_row(&self, c: &Cur, last_seen: i64) {
        if let Some(db) = self.db.as_deref() {
            let _ = db.focus_put(&FocusRow {
                id: c.id.clone(),
                mode: c.mode.as_str().into(),
                project_id: c.project_id.clone(),
                workspace_id: c.workspace_id.clone(),
                plan_id: c.plan_id.clone(),
                planned_ms: c.planned_ms,
                break_planned_ms: Some(c.break_planned_ms),
                started_at: c.started_at,
                ended_at: c.ended_at,
                active_ms: c.active_ms,
                break_ms: c.break_ms,
                state: row_state(c).into(),
                note: c.note.clone(),
                last_seen,
            });
        }
    }
    fn put_iv(
        &self,
        c: &Cur,
        seq: i64,
        kind: &str,
        start: i64,
        end: Option<i64>,
        reason: Option<&str>,
    ) {
        if let Some(db) = self.db.as_deref() {
            let _ = db.focus_interval_put(
                &c.id,
                &IntervalRow {
                    seq,
                    kind: kind.into(),
                    start_at: start,
                    end_at: end,
                    reason: reason.map(Into::into),
                },
            );
        }
    }

    fn wall_now(&self, c: &mut Cur) -> i64 {
        let w = self.clock.wall_ms().max(c.floor_wall);
        c.floor_wall = w;
        w
    }

    /// Start a counting segment (work or break) now.
    fn open_seg(&self, c: &mut Cur, mono: u64) {
        let w = self.wall_now(c);
        c.seq += 1;
        let kind = if c.phase == Phase::Work {
            "work"
        } else {
            "break"
        };
        self.put_iv(c, c.seq, kind, w, Some(w), None);
        c.seg = Some(Seg {
            seq: c.seq,
            start_wall: w,
            start_mono: mono,
        });
        c.last_mono = mono;
    }

    /// End the counting segment at monotonic time `mono` (wall time derived from the segment start).
    fn close_seg(&self, c: &mut Cur, mono: u64) -> i64 {
        let Some(s) = c.seg.take() else {
            return c.floor_wall;
        };
        let end = s.start_wall + mono.saturating_sub(s.start_mono) as i64;
        let end = end.max(s.start_wall);
        c.floor_wall = c.floor_wall.max(end);
        let kind = if c.phase == Phase::Work {
            "work"
        } else {
            "break"
        };
        self.put_iv(c, s.seq, kind, s.start_wall, Some(end), None);
        end
    }

    /// Account the time since the last observation; may complete the work block, end a break, or pause on a gap.
    fn advance(&self, c: &mut Cur, sigs: &mut Vec<FocusSignal>) {
        let mono = self.clock.mono_ms();
        if c.seg.is_none() {
            c.last_mono = mono;
            return;
        }
        let dt = mono.saturating_sub(c.last_mono);
        if dt > GAP_MS {
            // unobserved: nothing after the last observation counts
            let last = c.last_mono;
            let end = self.close_seg(c, last);
            let now = self.wall_now(c);
            c.seq += 1;
            self.put_iv(c, c.seq, "gap", end, Some(now.max(end)), Some("suspend"));
            c.last_mono = mono;
            match c.phase {
                Phase::Work => {
                    c.seq += 1;
                    self.put_iv(c, c.seq, "pause", now, None, Some("suspend"));
                    c.pause = Some(c.seq);
                    c.pause_reason = Some("suspend".into());
                    c.pauses += 1;
                    c.state = FocusState::Paused;
                    self.put_row(c, now);
                    sigs.push(Self::sig(c, Signal::Paused));
                }
                Phase::Break => {
                    self.put_row(c, now);
                    sigs.push(Self::sig(c, Signal::BreakEnded));
                    c.state = FocusState::Idle;
                }
            }
            return;
        }
        c.last_mono = mono;
        match c.phase {
            Phase::Work => {
                c.active_ms += dt as i64;
                if let Some(p) = c.planned_ms
                    && c.active_ms >= p
                {
                    let over = (c.active_ms - p) as u64;
                    c.active_ms = p;
                    let end = self.close_seg(c, mono.saturating_sub(over));
                    c.ended_at = Some(end);
                    c.state = FocusState::Completed;
                    self.put_row(c, end);
                    sigs.push(Self::sig(c, Signal::Completed));
                    return;
                }
            }
            Phase::Break => {
                c.break_ms += dt as i64;
                if c.break_ms >= c.break_planned_ms {
                    let over = (c.break_ms - c.break_planned_ms) as u64;
                    c.break_ms = c.break_planned_ms;
                    let end = self.close_seg(c, mono.saturating_sub(over));
                    self.put_row(c, end);
                    sigs.push(Self::sig(c, Signal::BreakEnded));
                    c.state = FocusState::Idle;
                    return;
                }
            }
        }
        if mono.saturating_sub(c.last_persist) >= PERSIST_MS {
            self.persist_live(c, mono);
        }
    }

    /// Write the counting segment's current end and the session totals (crash safety).
    fn persist_live(&self, c: &mut Cur, mono: u64) {
        c.last_persist = mono;
        if let Some(s) = &c.seg {
            let end = (s.start_wall + mono.saturating_sub(s.start_mono) as i64).max(s.start_wall);
            let kind = if c.phase == Phase::Work {
                "work"
            } else {
                "break"
            };
            self.put_iv(c, s.seq, kind, s.start_wall, Some(end), None);
            self.put_row(c, end);
        }
    }

    /// Advance the running session (called by the ticker every second while counting, and before every command).
    pub fn tick(&self) -> bool {
        let mut sigs = vec![];
        let counting = {
            let mut g = self.lock();
            if let Some(c) = g.cur.as_mut() {
                self.advance(c, &mut sigs);
            }
            Self::settle(&mut g);
            g.cur.as_ref().is_some_and(|c| c.seg.is_some())
        };
        self.emit(sigs);
        counting
    }

    /// Drop a finished current session (break ended / no break) into the outcome slot.
    fn settle(g: &mut Inner) {
        if g.cur.as_ref().is_some_and(|c| c.state == FocusState::Idle) {
            let c = g.cur.take().unwrap_or_else(|| unreachable!());
            g.outcome = Some((FocusState::Completed, c.id));
        }
    }

    /// Whether a segment is counting (the ticker sleeps longer when not).
    pub fn counting(&self) -> bool {
        self.lock().cur.as_ref().is_some_and(|c| c.seg.is_some())
    }

    // ── commands ──
    pub fn start(&self, input: &StartInput) -> Result<FocusStatus, FocusError> {
        let (work, brk) = input.mode.defaults();
        let work = match input.mode {
            Mode::Open => None,
            _ => {
                let w = input.work_min.or(work).unwrap_or(25);
                if !WORK_MIN.contains(&w) {
                    return Err(FocusError::Invalid("workMin"));
                }
                Some(w)
            }
        };
        let brk = input.break_min.unwrap_or(brk);
        if !BREAK_MIN.contains(&brk) {
            return Err(FocusError::Invalid("breakMin"));
        }
        for (v, f) in [
            (&input.project_id, "projectId"),
            (&input.workspace_id, "workspaceId"),
        ] {
            if let Some(v) = v
                && !valid_ref(v, 24)
            {
                return Err(FocusError::Invalid(f));
            }
        }
        if let Some(p) = &input.plan_id
            && !(p.len() == 18 && p.starts_with("pl") && valid_ref(p, 18))
        {
            return Err(FocusError::Invalid("planId"));
        }
        let note = input.note.clone().unwrap_or_default();
        if note.chars().count() > NOTE_MAX || note.chars().any(|c| c.is_control() && c != '\n') {
            return Err(FocusError::Invalid("note"));
        }
        let mut sigs = vec![];
        let status = {
            let mut g = self.lock();
            if let Some(c) = g.cur.as_mut() {
                self.advance(c, &mut sigs);
            }
            Self::settle(&mut g);
            match g.cur.as_ref().map(|c| c.state) {
                Some(FocusState::Running | FocusState::Paused) => return Err(FocusError::Busy),
                Some(FocusState::Break) => {
                    // starting new work ends the break now
                    let mut c = g.cur.take().unwrap_or_else(|| unreachable!());
                    let m = self.clock.mono_ms();
                    let end = self.close_seg(&mut c, m);
                    self.put_row(&c, end);
                    sigs.push(Self::sig(&c, Signal::BreakEnded));
                }
                _ => {
                    g.cur = None;
                }
            }
            let mono = self.clock.mono_ms();
            let wall = self.clock.wall_ms();
            let mut c = Cur {
                id: format!("fs{}", s_security::confirm::random_hex(8)),
                mode: input.mode,
                project_id: input.project_id.clone(),
                workspace_id: input.workspace_id.clone(),
                plan_id: input.plan_id.clone(),
                planned_ms: work.map(|m| m as i64 * 60_000),
                break_planned_ms: brk as i64 * 60_000,
                started_at: wall,
                ended_at: None,
                active_ms: 0,
                break_ms: 0,
                note,
                phase: Phase::Work,
                state: FocusState::Running,
                seg: None,
                pause: None,
                pause_reason: None,
                pauses: 0,
                seq: 0,
                last_mono: mono,
                floor_wall: wall,
                last_persist: mono,
            };
            self.put_row(&c, wall);
            self.open_seg(&mut c, mono);
            sigs.push(Self::sig(&c, Signal::Started));
            g.cur = Some(c);
            g.outcome = None;
            self.status_of(&g)
        };
        self.emit(sigs);
        Ok(status)
    }

    fn with_cur(
        &self,
        f: impl FnOnce(&Self, &mut Cur, &mut Vec<FocusSignal>) -> Result<(), FocusError>,
    ) -> Result<FocusStatus, FocusError> {
        let mut sigs = vec![];
        let r = {
            let mut g = self.lock();
            if let Some(c) = g.cur.as_mut() {
                self.advance(c, &mut sigs);
            }
            Self::settle(&mut g);
            match g.cur.as_mut() {
                None => Err(FocusError::State),
                Some(c) => f(self, c, &mut sigs),
            }
            .map(|_| {
                Self::settle(&mut g);
                // a terminal work outcome leaves the current slot
                if let Some(c) = g.cur.as_ref()
                    && matches!(c.state, FocusState::Cancelled | FocusState::Interrupted)
                {
                    let c = g.cur.take().unwrap_or_else(|| unreachable!());
                    g.outcome = Some((c.state, c.id));
                }
                self.status_of(&g)
            })
        };
        self.emit(sigs);
        r
    }

    pub fn pause(&self) -> Result<FocusStatus, FocusError> {
        self.with_cur(|me, c, sigs| {
            if c.state != FocusState::Running {
                return Err(FocusError::State);
            }
            let m = me.clock.mono_ms();
            let end = me.close_seg(c, m);
            c.seq += 1;
            me.put_iv(c, c.seq, "pause", end, None, Some("user"));
            c.pause = Some(c.seq);
            c.pause_reason = Some("user".into());
            c.pauses += 1;
            c.state = FocusState::Paused;
            me.put_row(c, end);
            sigs.push(Self::sig(c, Signal::Paused));
            Ok(())
        })
    }

    pub fn resume(&self) -> Result<FocusStatus, FocusError> {
        self.with_cur(|me, c, sigs| {
            if c.state != FocusState::Paused {
                return Err(FocusError::State);
            }
            let m = me.clock.mono_ms();
            let w = me.wall_now(c);
            if let Some(seq) = c.pause.take() {
                let start = me.pause_start(c, seq).unwrap_or(w);
                me.put_iv(
                    c,
                    seq,
                    "pause",
                    start,
                    Some(w.max(start)),
                    c.pause_reason.as_deref(),
                );
            }
            c.pause_reason = None;
            c.state = FocusState::Running;
            me.open_seg(c, m);
            me.put_row(c, w);
            sigs.push(Self::sig(c, Signal::Resumed));
            Ok(())
        })
    }

    fn pause_start(&self, c: &Cur, seq: i64) -> Option<i64> {
        let db = self.db.as_deref()?;
        let (_, iv) = db.focus_get(&c.id).ok()??;
        iv.into_iter().find(|i| i.seq == seq).map(|i| i.start_at)
    }

    /// End the work block early without completing it (`cancelled`; the observed time is kept).
    pub fn stop(&self) -> Result<FocusStatus, FocusError> {
        self.finish(FocusState::Cancelled)
    }

    /// Mark the work block done now (`completed`; required for open-ended sessions).
    pub fn complete(&self) -> Result<FocusStatus, FocusError> {
        self.finish(FocusState::Completed)
    }

    fn finish(&self, to: FocusState) -> Result<FocusStatus, FocusError> {
        self.with_cur(|me, c, sigs| {
            if !matches!(c.state, FocusState::Running | FocusState::Paused) {
                return Err(FocusError::State);
            }
            let m = me.clock.mono_ms();
            let end = if c.seg.is_some() {
                me.close_seg(c, m)
            } else {
                me.wall_now(c)
            };
            if let Some(seq) = c.pause.take() {
                let start = me.pause_start(c, seq).unwrap_or(end);
                me.put_iv(
                    c,
                    seq,
                    "pause",
                    start,
                    Some(end.max(start)),
                    c.pause_reason.as_deref(),
                );
            }
            c.pause_reason = None;
            c.ended_at = Some(end);
            c.state = to;
            if let Some(db) = me.db.as_deref() {
                let _ = db.focus_put(&FocusRow {
                    state: if to == FocusState::Cancelled {
                        "cancelled".into()
                    } else {
                        "completed".into()
                    },
                    ..me.row(c, end)
                });
            }
            sigs.push(Self::sig(
                c,
                if to == FocusState::Cancelled {
                    Signal::Cancelled
                } else {
                    Signal::Completed
                },
            ));
            Ok(())
        })
    }

    fn row(&self, c: &Cur, last_seen: i64) -> FocusRow {
        FocusRow {
            id: c.id.clone(),
            mode: c.mode.as_str().into(),
            project_id: c.project_id.clone(),
            workspace_id: c.workspace_id.clone(),
            plan_id: c.plan_id.clone(),
            planned_ms: c.planned_ms,
            break_planned_ms: Some(c.break_planned_ms),
            started_at: c.started_at,
            ended_at: c.ended_at,
            active_ms: c.active_ms,
            break_ms: c.break_ms,
            state: row_state(c).into(),
            note: c.note.clone(),
            last_seen,
        }
    }

    /// Add minutes to the planned work time (running, paused, or a just-completed block before its break).
    pub fn extend(&self, minutes: u32) -> Result<FocusStatus, FocusError> {
        if !EXTEND_MIN.contains(&minutes) {
            return Err(FocusError::Invalid("minutes"));
        }
        self.with_cur(|me, c, sigs| {
            let Some(p) = c.planned_ms else {
                return Err(FocusError::State);
            };
            if !matches!(
                c.state,
                FocusState::Running | FocusState::Paused | FocusState::Completed
            ) {
                return Err(FocusError::State);
            }
            let np = p + minutes as i64 * 60_000;
            if np > MAX_PLANNED_MS {
                return Err(FocusError::Invalid("minutes"));
            }
            c.planned_ms = Some(np);
            let m = me.clock.mono_ms();
            if c.state == FocusState::Completed {
                // reopen the same block; no new "started"
                c.ended_at = None;
                c.state = FocusState::Running;
                me.open_seg(c, m);
            }
            let w = me.wall_now(c);
            me.put_row(c, w);
            sigs.push(Self::sig(c, Signal::Changed));
            Ok(())
        })
    }

    pub fn start_break(&self) -> Result<FocusStatus, FocusError> {
        self.with_cur(|me, c, sigs| {
            if c.state != FocusState::Completed || c.break_planned_ms <= 0 {
                return Err(FocusError::State);
            }
            let m = me.clock.mono_ms();
            c.phase = Phase::Break;
            c.state = FocusState::Break;
            me.open_seg(c, m);
            let w = me.wall_now(c);
            me.put_row(c, w);
            sigs.push(Self::sig(c, Signal::BreakStarted));
            Ok(())
        })
    }

    /// Completed → no break; Break → end it now.
    pub fn skip_break(&self) -> Result<FocusStatus, FocusError> {
        self.with_cur(|me, c, sigs| match c.state {
            FocusState::Completed => {
                c.state = FocusState::Idle;
                Ok(())
            }
            FocusState::Break => {
                let m = me.clock.mono_ms();
                let end = me.close_seg(c, m);
                me.put_row(c, end);
                sigs.push(Self::sig(c, Signal::BreakEnded));
                c.state = FocusState::Idle;
                Ok(())
            }
            _ => Err(FocusError::State),
        })
    }

    /// Note of the current or a recorded session (stays local; never logged).
    pub fn set_note(&self, session_id: &str, note: &str) -> Result<(), FocusError> {
        if note.chars().count() > NOTE_MAX || note.chars().any(|c| c.is_control() && c != '\n') {
            return Err(FocusError::Invalid("note"));
        }
        if !(session_id.len() == 18 && session_id.starts_with("fs") && valid_ref(session_id, 18)) {
            return Err(FocusError::Invalid("sessionId"));
        }
        {
            let mut g = self.lock();
            if let Some(c) = g.cur.as_mut().filter(|c| c.id == session_id) {
                c.note = note.to_owned();
            }
        }
        match self.db.as_deref() {
            Some(db) => match db.focus_set_note(session_id, note) {
                Ok(true) => Ok(()),
                Ok(false) => Err(FocusError::NotFound),
                Err(_) => Err(FocusError::Storage),
            },
            None => Err(FocusError::Storage),
        }
    }

    /// S is closing: an open work block ends as `interrupted` now; a break ends.
    pub fn shutdown(&self) {
        let mut sigs = vec![];
        {
            let mut g = self.lock();
            if let Some(c) = g.cur.as_mut() {
                self.advance(c, &mut sigs);
                let m = self.clock.mono_ms();
                match c.state {
                    FocusState::Running | FocusState::Paused => {
                        let end = if c.seg.is_some() {
                            self.close_seg(c, m)
                        } else {
                            self.wall_now(c)
                        };
                        if let Some(seq) = c.pause.take() {
                            let start = self.pause_start(c, seq).unwrap_or(end);
                            self.put_iv(c, seq, "pause", start, Some(end.max(start)), Some("exit"));
                        }
                        c.ended_at = Some(end);
                        if let Some(db) = self.db.as_deref() {
                            let _ = db.focus_put(&FocusRow {
                                state: "interrupted".into(),
                                ..self.row(c, end)
                            });
                        }
                        sigs.push(Self::sig(c, Signal::Interrupted));
                    }
                    FocusState::Break => {
                        let end = self.close_seg(c, m);
                        self.put_row(c, end);
                    }
                    _ => {}
                }
            }
            g.cur = None;
        }
        self.emit(sigs);
    }

    fn status_of(&self, g: &Inner) -> FocusStatus {
        let at = self.clock.wall_ms() as f64;
        match &g.cur {
            Some(c) => FocusStatus {
                state: c.state,
                session_id: Some(c.id.clone()),
                mode: Some(c.mode),
                project_id: c.project_id.clone(),
                workspace_id: c.workspace_id.clone(),
                plan_id: c.plan_id.clone(),
                planned_ms: c.planned_ms.map(|v| v as f64),
                break_planned_ms: Some(c.break_planned_ms as f64),
                active_ms: c.active_ms as f64,
                break_ms: c.break_ms as f64,
                started_at: Some(c.started_at as f64),
                ticking: c.seg.is_some(),
                pauses: c.pauses,
                pause_reason: c.pause_reason.clone(),
                note: c.note.clone(),
                at,
            },
            None => FocusStatus {
                state: g.outcome.as_ref().map(|o| o.0).unwrap_or(FocusState::Idle),
                session_id: g.outcome.as_ref().map(|o| o.1.clone()),
                mode: None,
                project_id: None,
                workspace_id: None,
                plan_id: None,
                planned_ms: None,
                break_planned_ms: None,
                active_ms: 0.0,
                break_ms: 0.0,
                started_at: None,
                ticking: false,
                pauses: 0,
                pause_reason: None,
                note: String::new(),
                at,
            },
        }
    }

    /// Current status (advances the clock first, so a completion is never late by more than one call).
    pub fn status(&self) -> FocusStatus {
        let mut sigs = vec![];
        let st = {
            let mut g = self.lock();
            if let Some(c) = g.cur.as_mut() {
                self.advance(c, &mut sigs);
            }
            Self::settle(&mut g);
            self.status_of(&g)
        };
        self.emit(sigs);
        st
    }

    /// Persist a counting session now (before a Timeline / summary query reads the database).
    pub fn flush(&self) {
        let mut g = self.lock();
        let mono = self.clock.mono_ms();
        if let Some(c) = g.cur.as_mut()
            && c.seg.is_some()
        {
            self.persist_live(c, mono);
        }
    }
}
