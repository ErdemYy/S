//! Explainable summaries per bucket (day / week / month are just bucket lists the UI builds from local calendar
//! boundaries, so DST days are 23 or 25 hours long and month / year / leap-day edges come from the calendar).
//! Every figure is a union of observed intervals or a count of recorded events — no score, no estimate.
//! Focus (human), AI (reported by hooks) and automation (S's own runs) are separate figures; none is added to another.
use crate::interval::{self, Iv};
use crate::model::*;
use crate::query::{QueryError, merge_apps, ts};
use s_persistence::Db;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const MAX_BUCKETS: usize = 62;
pub const MAX_SPAN_MS: i64 = 120 * 86_400_000;
const ROWS: u32 = 20_000;

pub fn valid_day(d: &str) -> bool {
    let b = d.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |s: &[u8]| -> Option<u32> {
        s.iter().try_fold(0u32, |a, c| {
            c.is_ascii_digit().then(|| a * 10 + (c - b'0') as u32)
        })
    };
    let (Some(y), Some(m), Some(dd)) = (num(&b[0..4]), num(&b[5..7]), num(&b[8..10])) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (2020..=2100).contains(&y) && (1..=days).contains(&dd)
}

struct Data {
    work: Vec<(String, Iv)>,
    brk: Vec<Iv>,
    sessions: Vec<s_persistence::activity::FocusRow>,
    ai: Vec<(Option<String>, Iv)>,
    auto: Vec<Iv>,
    ws: Vec<(Option<String>, i64)>,
    opens: Vec<(Option<String>, i64)>,
    apps: Vec<(String, i64, i64)>,
    up: Vec<Iv>,
}

pub fn summarize(
    db: &Db,
    q: &SummaryQuery,
    now: i64,
    default_goal: u32,
) -> Result<Vec<BucketSummary>, QueryError> {
    if q.buckets.is_empty() || q.buckets.len() > MAX_BUCKETS {
        return Err(QueryError::Invalid("buckets"));
    }
    if let Some(p) = &q.project_id
        && !valid_ref(p, 24)
    {
        return Err(QueryError::Invalid("projectId"));
    }
    let mut bs: Vec<(i64, i64, Option<String>)> = vec![];
    for b in &q.buckets {
        let (f, t) = (ts(b.from, "from")?, ts(b.to, "to")?);
        if t <= f || t - f > 32 * 86_400_000 {
            return Err(QueryError::Invalid("bucket"));
        }
        if let Some(prev) = bs.last()
            && f < prev.1
        {
            return Err(QueryError::Invalid("bucketOrder"));
        }
        if let Some(d) = &b.day
            && !valid_day(d)
        {
            return Err(QueryError::Invalid("day"));
        }
        bs.push((f, t, b.day.clone()));
    }
    let (lo, hi) = (bs[0].0, bs[bs.len() - 1].1);
    if hi - lo > MAX_SPAN_MS {
        return Err(QueryError::Invalid("span"));
    }
    let pf = q.project_id.as_deref();
    let keep = |p: &Option<String>| pf.is_none_or(|x| p.as_deref() == Some(x));

    // ── load once ──
    let sessions: Vec<_> = db
        .focus_range(lo, hi, ROWS)?
        .into_iter()
        .filter(|s| keep(&s.project_id))
        .collect();
    let sp: HashMap<String, Option<String>> = sessions
        .iter()
        .map(|s| (s.id.clone(), s.project_id.clone()))
        .collect();
    let mut d = Data {
        work: vec![],
        brk: vec![],
        sessions: vec![],
        ai: vec![],
        auto: vec![],
        ws: vec![],
        opens: vec![],
        apps: vec![],
        up: db.uptime_range(lo, hi)?,
    };
    for (sid, iv) in db.focus_intervals_range(lo, hi, ROWS)? {
        let Some(p) = sp.get(&sid) else { continue };
        let Some(end) = iv.end_at else { continue };
        match iv.kind.as_str() {
            "work" => d
                .work
                .push((p.clone().unwrap_or_default(), (iv.start_at, end))),
            "break" => d.brk.push((iv.start_at, end)),
            _ => {}
        }
    }
    d.sessions = sessions;
    for s in db.src_ai(lo, hi, ROWS)? {
        // sessions the user marked "testing" are not part of the figures
        if s.extra.as_deref() == Some("testing") || !keep(&s.project_id) {
            continue;
        }
        if let Some(e) = s.end {
            d.ai.push((s.project_id, (s.start, e)));
        }
    }
    if pf.is_none() {
        for s in db.src_automation(lo, hi, ROWS)? {
            d.auto.push((s.start, s.end.unwrap_or(s.start)));
        }
        d.apps = merge_apps(db.app_range(lo, hi)?, 10_000);
    }
    for s in db.src_workspaces(lo, hi, ROWS)? {
        if keep(&s.project_id) {
            d.ws.push((s.project_id, s.start));
        }
    }
    for e in db.act_events_range(lo, hi, ROWS)? {
        if e.kind == IngestKind::ProjectOpened.as_str() && keep(&e.project_id) {
            d.opens.push((e.project_id, e.at));
        }
    }
    let days: Vec<&String> = bs.iter().filter_map(|b| b.2.as_ref()).collect();
    let goals: HashMap<String, i64> = match (days.iter().min(), days.iter().max()) {
        (Some(a), Some(b)) => db.focus_goals_between(a, b)?.into_iter().collect(),
        _ => HashMap::new(),
    };

    let mut out = vec![];
    for (f, t, day) in bs {
        let work: Vec<Iv> = d.work.iter().map(|x| x.1).collect();
        let focus_ms = interval::total_in(&work, f, t);
        let mut by_project: BTreeMap<String, Vec<Iv>> = BTreeMap::new();
        for (p, iv) in &d.work {
            if !p.is_empty() {
                by_project.entry(p.clone()).or_default().push(*iv);
            }
        }
        let mut focus_by_project: Vec<Share> = by_project
            .into_iter()
            .map(|(id, v)| Share {
                id,
                ms: interval::total_in(&v, f, t) as f64,
            })
            .filter(|s| s.ms > 0.0)
            .collect();
        focus_by_project.sort_by(|a, b| b.ms.total_cmp(&a.ms));
        let ended_in = |s: &s_persistence::activity::FocusRow, st: &str| {
            s.state == st && s.ended_at.is_some_and(|e| e >= f && e < t)
        };
        let ai: Vec<Iv> = d.ai.iter().map(|x| x.1).collect();
        let mut projects: BTreeSet<String> = BTreeSet::new();
        for (p, iv) in &d.work {
            if !p.is_empty() && iv.1 > f && iv.0 < t {
                projects.insert(p.clone());
            }
        }
        for (p, iv) in &d.ai {
            if let Some(p) = p
                && iv.1 > f
                && iv.0 < t
            {
                projects.insert(p.clone());
            }
        }
        for (p, at) in d.opens.iter().chain(d.ws.iter()) {
            if let Some(p) = p
                && *at >= f
                && *at < t
            {
                projects.insert(p.clone());
            }
        }
        let projects: Vec<String> = projects.into_iter().filter(|p| valid_ref(p, 24)).collect();
        let app_iv: Vec<Iv> = d.apps.iter().map(|x| (x.1, x.2)).collect();
        let app_ms = interval::total_in(&app_iv, f, t);
        let mut per_app: BTreeMap<&str, Vec<Iv>> = BTreeMap::new();
        for (a, s, e) in &d.apps {
            per_app.entry(a.as_str()).or_default().push((*s, *e));
        }
        let mut top_apps: Vec<Share> = per_app
            .into_iter()
            .map(|(a, v)| Share {
                id: a.into(),
                ms: interval::total_in(&v, f, t) as f64,
            })
            .filter(|s| s.ms > 0.0)
            .collect();
        top_apps.sort_by(|a, b| b.ms.total_cmp(&a.ms));
        top_apps.truncate(6);
        let observed_ms = interval::total_in(&d.up, f, t);
        let sessions_completed = d
            .sessions
            .iter()
            .filter(|s| ended_in(s, "completed"))
            .count() as u32;
        let sessions_cancelled = d
            .sessions
            .iter()
            .filter(|s| ended_in(s, "cancelled"))
            .count() as u32;
        let sessions_interrupted = d
            .sessions
            .iter()
            .filter(|s| ended_in(s, "interrupted"))
            .count() as u32;
        let ai_sessions = d.ai.iter().filter(|x| x.1.0 >= f && x.1.0 < t).count() as u32;
        let automation_runs = d.auto.iter().filter(|x| x.0 >= f && x.0 < t).count() as u32;
        let workspace_activations = d.ws.iter().filter(|x| x.1 >= f && x.1 < t).count() as u32;
        let project_opens = d.opens.iter().filter(|x| x.1 >= f && x.1 < t).count() as u32;
        let anything = observed_ms > 0
            || focus_ms > 0
            || ai_sessions > 0
            || automation_runs > 0
            || workspace_activations > 0
            || project_opens > 0;
        let coverage = if f > now {
            Coverage::Future
        } else if anything {
            Coverage::Observed
        } else {
            Coverage::NotObserved
        };
        let (plans_total, plans_done) = match &day {
            Some(dk) => {
                let p = db.plans_for_day(dk)?;
                (
                    p.iter().filter(|x| x.state != "cancelled").count() as u32,
                    p.iter().filter(|x| x.state == "done").count() as u32,
                )
            }
            None => (0, 0),
        };
        out.push(BucketSummary {
            from: f as f64,
            to: t as f64,
            goal_min: day.as_ref().map(|dk| {
                goals
                    .get(dk)
                    .map(|m| (*m).clamp(0, 960) as u32)
                    .unwrap_or(default_goal)
            }),
            day,
            coverage,
            observed_ms: observed_ms as f64,
            focus_ms: focus_ms as f64,
            break_ms: interval::total_in(&d.brk, f, t) as f64,
            sessions_completed,
            sessions_cancelled,
            sessions_interrupted,
            ai_ms: interval::total_in(&ai, f, t) as f64,
            ai_sessions,
            automation_runs,
            automation_ms: interval::total_in(&d.auto, f, t) as f64,
            workspace_activations,
            project_opens,
            projects,
            focus_by_project,
            focus_by_hour: interval::per_hour(&work, f, t),
            app_ms: (app_ms > 0).then_some(app_ms as f64),
            top_apps,
            plans_total,
            plans_done,
        });
    }
    Ok(out)
}
