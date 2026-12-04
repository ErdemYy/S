//! Central ingestion for events that have no history table of their own. Every event is validated, then
//! de-duplicated twice: a short in-memory window (bursts) and the database's unique idempotency key (repeats across
//! restarts). The queue is bounded: when it is full the event is dropped and counted, never blocking the producer.
use crate::model::*;
use s_persistence::Db;
use s_persistence::activity::EventRow;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};

pub const QUEUE: usize = 256;
const RECENT: usize = 512;

enum Msg {
    Event(Box<EventRow>),
    /// ack once everything queued before it is written (tests, QA, queries that must see the latest events)
    Flush(SyncSender<()>),
}

#[derive(Default)]
struct Stats {
    accepted: AtomicU32,
    duplicates: AtomicU32,
    rejected: AtomicU32,
    dropped: AtomicU32,
    queued: AtomicU32,
}

pub struct Hub {
    tx: Option<SyncSender<Msg>>,
    recent: Mutex<VecDeque<String>>,
    stats: Arc<Stats>,
}

impl Hub {
    pub fn new(db: Option<Arc<Db>>) -> Self {
        let stats = Arc::new(Stats::default());
        let tx = db.and_then(|db| {
            let (tx, rx) = sync_channel::<Msg>(QUEUE);
            let st = stats.clone();
            std::thread::Builder::new()
                .name("s-activity-hub".into())
                .spawn(move || worker(db, rx, st))
                .ok()
                .map(|_| tx)
        });
        Self {
            tx,
            recent: Mutex::new(VecDeque::with_capacity(RECENT)),
            stats,
        }
    }

    /// Validate and queue one event. Never blocks.
    pub fn ingest(&self, e: Ingest, now: i64) -> Result<(), Reject> {
        if let Err(r) = e.validate(now) {
            self.stats.rejected.fetch_add(1, Ordering::Relaxed);
            return Err(r);
        }
        let Some(tx) = &self.tx else {
            return Err(Reject::Unavailable);
        };
        {
            let mut r = self.recent.lock().unwrap_or_else(|p| p.into_inner());
            if r.iter().any(|k| *k == e.dedup) {
                self.stats.duplicates.fetch_add(1, Ordering::Relaxed);
                return Err(Reject::Duplicate);
            }
            if r.len() == RECENT {
                r.pop_front();
            }
            r.push_back(e.dedup.clone());
        }
        let row = EventRow {
            id: format!("ev{}", s_security::confirm::random_hex(8)),
            kind: e.kind.as_str().into(),
            source: e.kind.source().as_str().into(),
            at: e.at,
            duration_ms: e.duration_ms,
            project_id: e.project_id,
            workspace_id: e.workspace_id,
            session_id: e.session_id,
            evidence: e.kind.evidence().into(),
            confidence: e.kind.confidence().as_str().into(),
            subject: safe_subject(&e.subject).unwrap_or_default(),
            dedup: e.dedup,
        };
        match tx.try_send(Msg::Event(Box::new(row))) {
            Ok(()) => {
                self.stats.queued.fetch_add(1, Ordering::Relaxed);
                Ok(())
            }
            Err(TrySendError::Full(_)) => {
                self.stats.dropped.fetch_add(1, Ordering::Relaxed);
                Err(Reject::QueueFull)
            }
            Err(TrySendError::Disconnected(_)) => Err(Reject::Unavailable),
        }
    }

    /// Wait (bounded) until everything queued so far is written.
    pub fn flush(&self) {
        if let Some(tx) = &self.tx {
            let (ack, done) = sync_channel(1);
            if tx.send(Msg::Flush(ack)).is_ok() {
                let _ = done.recv_timeout(std::time::Duration::from_secs(5));
            }
        }
    }

    pub fn stats(&self) -> HubStats {
        HubStats {
            accepted: self.stats.accepted.load(Ordering::Relaxed),
            duplicates: self.stats.duplicates.load(Ordering::Relaxed),
            rejected: self.stats.rejected.load(Ordering::Relaxed),
            dropped: self.stats.dropped.load(Ordering::Relaxed),
            queued: self.stats.queued.load(Ordering::Relaxed),
        }
    }
}

fn worker(db: Arc<Db>, rx: Receiver<Msg>, st: Arc<Stats>) {
    while let Ok(first) = rx.recv() {
        let mut batch = vec![];
        let mut acks = vec![];
        let mut next = Some(first);
        while let Some(m) = next.take() {
            match m {
                Msg::Event(e) => batch.push(*e),
                Msg::Flush(a) => acks.push(a),
            }
            if batch.len() < 64 {
                next = rx.try_recv().ok();
            }
        }
        if !batch.is_empty() {
            let n = batch.len() as u32;
            st.queued
                .fetch_sub(n.min(st.queued.load(Ordering::Relaxed)), Ordering::Relaxed);
            match db.act_events_insert(&batch) {
                Ok(new) => {
                    st.accepted.fetch_add(new as u32, Ordering::Relaxed);
                    // same idempotency key already stored (e.g. before a restart)
                    st.duplicates.fetch_add(n - new as u32, Ordering::Relaxed);
                }
                Err(_) => {
                    st.dropped.fetch_add(n, Ordering::Relaxed);
                }
            }
        }
        for a in acks {
            let _ = a.send(());
        }
    }
}
