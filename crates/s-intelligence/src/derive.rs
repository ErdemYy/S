//! Derived, never-stored views: project continuity, analytics, the daily briefing, recommendations, memory
//! suggestions, automation proposals, goal progress and the Assistant context pack. Rules:
//! - every statement comes from a real record (Timeline, Focus, AI tasks, the user's memories / goals / plans);
//! - what S did not observe is reported as unknown / insufficient, never as zero work;
//! - AI runtime is never added to human focus time; uptime is not work time;
//! - one occurrence is never a habit (suggestions need repeats on several days);
//! - nothing here starts, edits or runs anything.
use crate::engine::{Intel, MemFilter, STALE_DAYS, relevance};
use crate::guard;
use crate::model::*;
use crate::source::{AiTask, Session};
use std::collections::{BTreeMap, BTreeSet};

const DAY_MS: f64 = 86_400_000.0;
const MAX_RECS: usize = 6;
const MAX_CONT: usize = 5;
pub const CONTEXT_BUDGET: u32 = 1500;
pub const CONTEXT_MAX_ITEMS: usize = 10;

/// (fingerprint, category, content, project, evidence) of a memory suggestion candidate
type Candidate = (String, Category, String, Option<String>, Vec<Evidence>);

fn p<const N: usize>(kv: [(&str, String); N]) -> BTreeMap<String, String> {
    kv.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

fn ev(
    key: &str,
    params: BTreeMap<String, String>,
    count: u32,
    first: Option<f64>,
    last: Option<f64>,
) -> Evidence {
    Evidence {
        key: key.into(),
        params,
        count,
        first_at: first,
        last_at: last,
    }
}

fn is_active_ai(s: &str) -> bool {
    matches!(s, "queued" | "running" | "waitingDeps" | "starting")
}

impl Intel {
    /// Start of the local day containing `t` (UTC ms).
    pub(crate) fn day_start(&self, t: f64) -> f64 {
        let off = self.src.utc_offset_min() as f64 * 60_000.0;
        ((t + off) / DAY_MS).floor() * DAY_MS - off
    }
    fn range_bounds(&self, r: Range) -> (f64, f64) {
        let now = (self.now)();
        let today = self.day_start(now);
        let from = match r {
            Range::Day => today,
            Range::Week => today - 6.0 * DAY_MS,
            Range::Month => today - 29.0 * DAY_MS,
        };
        (from, now)
    }
    /// Monday 00:00 local of the current week.
    fn week_start(&self) -> f64 {
        let now = (self.now)();
        let today = self.day_start(now);
        let off = self.src.utc_offset_min() as f64 * 60_000.0;
        // 1970-01-01 was a Thursday → weekday index with Monday = 0
        let days = ((today + off) / DAY_MS).round() as i64;
        let wd = (days + 3).rem_euclid(7) as f64;
        today - wd * DAY_MS
    }

    // ── goals ──
    pub fn goals(&self) -> Vec<GoalView> {
        let projects = self.src.projects();
        let week = self.week_start();
        let sessions = self.src.sessions(week, (self.now)());
        let today = day_key(
            self.day_start((self.now)()) + 12.0 * 3_600_000.0,
            self.src.utc_offset_min(),
        );
        let mut out: Vec<GoalView> = self
            .goals_raw()
            .into_iter()
            .map(|g| {
                let done_ms = g.milestones.iter().filter(|m| m.done).count() as u32;
                let measured = (g.kind == GoalKind::WeeklyFocus).then(|| {
                    (sessions
                        .iter()
                        .filter(|s| g.project_id.is_none() || s.project_id == g.project_id)
                        .map(|s| s.active_ms)
                        .sum::<f64>()
                        / 60_000.0)
                        .floor() as u32
                });
                let percent = if g.done {
                    Some(100)
                } else if let (Some(m), Some(t)) = (measured, g.target_minutes) {
                    Some(((m as f64 / t.max(1) as f64) * 100.0).min(100.0).floor() as u32)
                } else if !g.milestones.is_empty() {
                    Some(done_ms * 100 / g.milestones.len() as u32)
                } else {
                    None
                };
                let status = if g.done {
                    "done"
                } else if let Some(d) = &g.due {
                    if d.as_str() < today.as_str() {
                        "overdue"
                    } else if d.as_str() <= add_days(&today, 3).as_str() {
                        "due"
                    } else {
                        "open"
                    }
                } else if percent.is_some_and(|x| x >= 100) {
                    "onTrack"
                } else {
                    "open"
                };
                let project_name = g
                    .project_id
                    .as_ref()
                    .and_then(|p| projects.iter().find(|x| &x.id == p).map(|x| x.name.clone()));
                GoalView {
                    percent,
                    measured_minutes: measured,
                    milestones_done: done_ms,
                    status: status.into(),
                    project_name,
                    goal: g,
                }
            })
            .collect();
        out.sort_by(|a, b| {
            a.goal
                .archived
                .cmp(&b.goal.archived)
                .then(b.goal.updated_at.total_cmp(&a.goal.updated_at))
        });
        out
    }

    // ── project continuity ──
    pub fn continuity(&self, project_id: &str) -> crate::engine::R<Continuity> {
        let projects = self.src.projects();
        let pr =
            projects
                .iter()
                .find(|x| x.id == project_id)
                .ok_or(crate::engine::IntError::new(
                    crate::engine::ErrKind::NotFound,
                    "int.err.project",
                ))?;
        let tasks = self.src.ai_tasks();
        let now = (self.now)();
        let tl = self.src.timeline(now - 30.0 * DAY_MS, now);
        let sessions = self.src.sessions(now - 30.0 * DAY_MS, now);
        let mems = self.load_all();
        Ok(self.build_continuity(
            &pr.id,
            &pr.name,
            &tasks,
            tl.as_ref(),
            &sessions,
            &mems,
            true,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn build_continuity(
        &self,
        id: &str,
        name: &str,
        tasks: &[AiTask],
        tl: Option<&crate::source::Timeline>,
        sessions: &[Session],
        mems: &[Memory],
        with_git: bool,
    ) -> Continuity {
        let pid = Some(id.to_owned());
        let mine = |m: &&Memory| m.project_id == pid && m.state == MemState::Active && m.enabled;
        let last_event = tl.and_then(|t| {
            t.events
                .iter()
                .filter(|e| e.project_id == pid)
                .max_by(|a, b| a.start.total_cmp(&b.start))
                .map(|e| (e.event.clone(), e.start))
        });
        let last_focus = sessions
            .iter()
            .filter(|s| s.project_id == pid)
            .max_by(|a, b| a.started_at.total_cmp(&b.started_at))
            .map(|s| FocusBrief {
                at: s.started_at,
                minutes: (s.active_ms / 60_000.0).floor() as u32,
                state: s.state.clone(),
            });
        let brief = |t: &AiTask| AiBrief {
            id: t.id.clone(),
            title: t.title.clone(),
            provider: t.provider.clone(),
            state: t.state.clone(),
            updated_at: t.updated_at,
        };
        let ai_active: Vec<AiBrief> = tasks
            .iter()
            .filter(|t| {
                t.project_id == pid && (is_active_ai(&t.state) || t.state == "awaitingApproval")
            })
            .map(brief)
            .collect();
        let ai_review: Vec<AiBrief> = tasks
            .iter()
            .filter(|t| {
                t.project_id == pid
                    && t.state == "completed"
                    && t.review.as_deref() == Some("pending")
            })
            .map(brief)
            .collect();
        let mut sorted: Vec<&Memory> = mems.iter().filter(mine).collect();
        sorted.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then(b.updated_at.total_cmp(&a.updated_at))
        });
        let of = |c: Category, n: usize| {
            sorted
                .iter()
                .filter(|m| m.category == c)
                .take(n)
                .map(|m| (*m).clone())
                .collect::<Vec<_>>()
        };
        let decisions = of(Category::ProjectDecision, 3);
        let next_steps = of(Category::NextStep, 5);
        let last_note = of(Category::Note, 1).into_iter().next();
        let related: Vec<SourceRef> = sorted
            .iter()
            .filter_map(|m| m.source_ref.clone())
            .filter(|r| r.kind != "project")
            .take(5)
            .collect();
        let goal_tasks: Vec<Step> = self
            .goals_raw()
            .into_iter()
            .filter(|g| g.project_id == pid && !g.done && !g.archived)
            .flat_map(|g| {
                let gid = g.id.clone();
                let gt = g.title.clone();
                let open: Vec<Step> = g
                    .milestones
                    .iter()
                    .filter(|m| !m.done)
                    .take(3)
                    .map(|m| Step {
                        key: "int.step.milestone".into(),
                        text: m.title.clone(),
                        source: SourceRef {
                            kind: "report".into(),
                            id: gid.clone(),
                            label: gt.clone(),
                        },
                        route: Some("#/intelligence/goals".into()),
                    })
                    .collect();
                if open.is_empty() {
                    vec![Step {
                        key: "int.step.goal".into(),
                        text: gt.clone(),
                        source: SourceRef {
                            kind: "report".into(),
                            id: gid,
                            label: gt,
                        },
                        route: Some("#/intelligence/goals".into()),
                    }]
                } else {
                    open
                }
            })
            .take(6)
            .collect();
        // the plan: user's next steps → AI results to review → AI waiting for approval → open goal items
        let mut plan: Vec<Step> = vec![];
        for m in &next_steps {
            plan.push(Step {
                key: "int.step.next".into(),
                text: m.content.clone(),
                source: SourceRef {
                    kind: "project".into(),
                    id: id.into(),
                    label: name.into(),
                },
                route: Some(format!("#/intelligence/memory/{}", m.id)),
            });
        }
        for t in &ai_review {
            plan.push(Step {
                key: "int.step.review".into(),
                text: t.title.clone(),
                source: SourceRef {
                    kind: "aiTask".into(),
                    id: t.id.clone(),
                    label: t.title.clone(),
                },
                route: Some(format!("#/ai/tasks/{}", t.id)),
            });
        }
        for t in ai_active.iter().filter(|t| t.state == "awaitingApproval") {
            plan.push(Step {
                key: "int.step.approve".into(),
                text: t.title.clone(),
                source: SourceRef {
                    kind: "aiTask".into(),
                    id: t.id.clone(),
                    label: t.title.clone(),
                },
                route: Some(format!("#/ai/tasks/{}", t.id)),
            });
        }
        plan.extend(goal_tasks.iter().cloned());
        plan.truncate(8);
        let last_at = [
            last_event.as_ref().map(|e| e.1),
            last_focus.as_ref().map(|f| f.at),
            tasks
                .iter()
                .filter(|t| t.project_id == pid)
                .map(|t| t.updated_at)
                .reduce(f64::max),
            sorted.first().map(|m| m.updated_at),
        ]
        .into_iter()
        .flatten()
        .reduce(f64::max);
        let status = if ai_active.iter().any(|t| is_active_ai(&t.state)) {
            "running"
        } else if ai_active.iter().any(|t| t.state == "awaitingApproval") {
            "awaitingApproval"
        } else if !plan.is_empty() {
            "openItems"
        } else if last_at.is_some() {
            "idle"
        } else {
            "noData"
        };
        Continuity {
            project_id: id.into(),
            project_name: name.into(),
            status: status.into(),
            git: if with_git { self.src.git(id) } else { None },
            last_event,
            last_focus,
            ai_active,
            ai_review,
            decisions,
            next_steps,
            open_tasks: goal_tasks,
            related,
            last_note,
            plan,
            last_at,
        }
    }

    /// Resume cards: favourites first, then projects with the most recent S activity. Projects with nothing
    /// observed are left out (no invented history).
    pub fn continuity_list(&self, limit: usize) -> Vec<Continuity> {
        let now = (self.now)();
        let projects = self.src.projects();
        let tasks = self.src.ai_tasks();
        let tl = self.src.timeline(now - 30.0 * DAY_MS, now);
        let sessions = self.src.sessions(now - 30.0 * DAY_MS, now);
        let mems = self.load_all();
        let favs = self.profile().favorite_projects;
        let mut cards: Vec<Continuity> = projects
            .iter()
            .map(|p| {
                self.build_continuity(&p.id, &p.name, &tasks, tl.as_ref(), &sessions, &mems, false)
            })
            .filter(|c| c.status != "noData" || favs.contains(&c.project_id))
            .collect();
        cards.sort_by(|a, b| {
            favs.contains(&b.project_id)
                .cmp(&favs.contains(&a.project_id))
                .then(
                    b.last_at
                        .unwrap_or(0.0)
                        .total_cmp(&a.last_at.unwrap_or(0.0)),
                )
        });
        cards.truncate(limit.clamp(1, MAX_CONT * 4));
        // git only for the first cards (vetted reads, bounded)
        for c in cards.iter_mut().take(3) {
            c.git = self.src.git(&c.project_id);
        }
        cards
    }

    // ── analytics ──
    pub fn analytics(&self, r: Range) -> Analytics {
        let (from, to) = self.range_bounds(r);
        let projects = self.src.projects();
        let sessions: Vec<Session> = self.src.sessions(from, to);
        let tl = self.src.timeline(from, to);
        let coverage_ms: f64 = tl
            .as_ref()
            .map(|t| {
                t.coverage
                    .iter()
                    .map(|(a, b)| (b.min(to) - a.max(from)).max(0.0))
                    .sum()
            })
            .unwrap_or(0.0);
        let mut days: BTreeSet<i64> = BTreeSet::new();
        if let Some(t) = &tl {
            for (a, b) in &t.coverage {
                let mut d = self.day_start(a.max(from));
                while d < b.min(to) {
                    days.insert((d / DAY_MS).round() as i64);
                    d += DAY_MS;
                }
            }
        }
        let mut by: BTreeMap<Option<String>, (f64, u32)> = BTreeMap::new();
        for s in &sessions {
            let e = by.entry(s.project_id.clone()).or_default();
            e.0 += s.active_ms;
            e.1 += 1;
        }
        let mut by_project: Vec<ProjectMinutes> = by
            .into_iter()
            .map(|(pid, (ms, n))| ProjectMinutes {
                name: pid
                    .as_ref()
                    .and_then(|p| projects.iter().find(|x| &x.id == p).map(|x| x.name.clone())),
                project_id: pid,
                minutes: (ms / 60_000.0).floor() as u32,
                sessions: n,
            })
            .collect();
        by_project.sort_by_key(|a| std::cmp::Reverse(a.minutes));
        let tasks = self.src.ai_tasks();
        let in_range = |t: f64| t >= from && t < to;
        let count = |lane: &str, ev: Option<&str>| -> u32 {
            tl.as_ref()
                .map(|t| {
                    t.events
                        .iter()
                        .filter(|e| e.lane == lane && ev.is_none_or(|x| e.event.starts_with(x)))
                        .count() as u32
                })
                .unwrap_or(0)
        };
        let span_ms = (to - from).max(1.0);
        Analytics {
            range: r,
            from,
            to,
            observed_hours: (coverage_ms / 3_600_000.0 * 10.0).round() / 10.0,
            insufficient: tl.is_none() || coverage_ms < span_ms * 0.02,
            focus_minutes: (sessions.iter().map(|s| s.active_ms).sum::<f64>() / 60_000.0).floor()
                as u32,
            focus_sessions: sessions.len() as u32,
            focus_completed: sessions.iter().filter(|s| s.state == "completed").count() as u32,
            by_project,
            ai_created: tasks.iter().filter(|t| in_range(t.created_at)).count() as u32,
            ai_completed: tasks
                .iter()
                .filter(|t| t.state == "completed" && in_range(t.updated_at))
                .count() as u32,
            ai_failed: tasks
                .iter()
                .filter(|t| t.state == "failed" && in_range(t.updated_at))
                .count() as u32,
            ai_open: tasks
                .iter()
                .filter(|t| {
                    is_active_ai(&t.state) || t.state == "awaitingApproval" || t.state == "draft"
                })
                .count() as u32,
            automation_runs: count("automation", None),
            workspace_activations: count("workspace", None),
            apps_launched: count("project", Some("appLaunch")) + count("app", Some("launch")),
            observed_days: days.len() as u32,
            goals: self.goals(),
        }
    }

    // ── recommendations ──
    pub fn recommendations(&self) -> Vec<Recommendation> {
        let s = self.settings();
        if !s.enabled || !s.recommendations {
            return vec![];
        }
        let now = (self.now)();
        let dismissed = self.dismissed();
        let tasks = self.src.ai_tasks();
        let mut out: Vec<Recommendation> = vec![];
        for t in tasks
            .iter()
            .filter(|t| t.state == "completed" && t.review.as_deref() == Some("pending"))
            .take(3)
        {
            out.push(Recommendation {
                key: format!("aiReview:{}", t.id),
                kind: "int.rec.aiReview".into(),
                params: p([("title", t.title.clone()), ("provider", t.provider.clone())]),
                evidence: vec![ev(
                    "int.ev.aiCompleted",
                    p([("title", t.title.clone())]),
                    1,
                    None,
                    Some(t.updated_at),
                )],
                route: Some(format!("#/ai/tasks/{}", t.id)),
                priority: 80,
            });
        }
        for t in tasks
            .iter()
            .filter(|t| t.state == "awaitingApproval")
            .take(3)
        {
            out.push(Recommendation {
                key: format!("aiApprove:{}", t.id),
                kind: "int.rec.aiApprove".into(),
                params: p([("title", t.title.clone())]),
                evidence: vec![ev(
                    "int.ev.aiAwaiting",
                    p([("title", t.title.clone())]),
                    1,
                    None,
                    Some(t.updated_at),
                )],
                route: Some(format!("#/ai/tasks/{}", t.id)),
                priority: 90,
            });
        }
        for t in tasks
            .iter()
            .filter(|t| t.state == "draft" && now - t.updated_at > 7.0 * DAY_MS)
            .take(2)
        {
            let days = ((now - t.updated_at) / DAY_MS).floor() as u32;
            out.push(Recommendation {
                key: format!("aiStale:{}", t.id),
                kind: "int.rec.aiStale".into(),
                params: p([("title", t.title.clone()), ("days", days.to_string())]),
                evidence: vec![ev(
                    "int.ev.draftAge",
                    p([("days", days.to_string())]),
                    1,
                    Some(t.created_at),
                    Some(t.updated_at),
                )],
                route: Some(format!("#/ai/tasks/{}", t.id)),
                priority: 40,
            });
        }
        for g in self
            .goals()
            .into_iter()
            .filter(|g| !g.goal.archived && (g.status == "due" || g.status == "overdue"))
        {
            out.push(Recommendation {
                key: format!("goalDue:{}", g.goal.id),
                kind: if g.status == "overdue" {
                    "int.rec.goalOverdue".into()
                } else {
                    "int.rec.goalDue".into()
                },
                params: p([
                    ("title", g.goal.title.clone()),
                    ("due", g.goal.due.clone().unwrap_or_default()),
                ]),
                evidence: vec![ev(
                    "int.ev.goalDue",
                    p([("due", g.goal.due.clone().unwrap_or_default())]),
                    1,
                    None,
                    None,
                )],
                route: Some("#/intelligence/goals".into()),
                priority: 60,
            });
        }
        let plans = self.src.day_plan();
        let open_plans = plans.iter().filter(|x| x.state == "planned").count();
        if open_plans > 0 {
            out.push(Recommendation {
                key: format!("dayPlan:{}", (self.day_start(now) / DAY_MS) as i64),
                kind: "int.rec.dayPlan".into(),
                params: p([("n", open_plans.to_string())]),
                evidence: vec![ev(
                    "int.ev.plans",
                    p([("n", open_plans.to_string())]),
                    open_plans as u32,
                    None,
                    None,
                )],
                route: Some("#/focus".into()),
                priority: 50,
            });
        }
        // repeated focus length → offer to save it in the profile (only if not already set)
        if self.profile().focus_minutes.is_none()
            && let Some((min, n, first, last, days)) = self.repeated_focus_length()
        {
            out.push(Recommendation {
                key: format!("focusLength:{min}"),
                kind: "int.rec.focusLength".into(),
                params: p([("min", min.to_string()), ("n", n.to_string())]),
                evidence: vec![ev(
                    "int.ev.focusLength",
                    p([("min", min.to_string()), ("days", days.to_string())]),
                    n,
                    Some(first),
                    Some(last),
                )],
                route: Some("#/intelligence/profile".into()),
                priority: 30,
            });
        }
        let pending = self
            .load_all()
            .iter()
            .filter(|m| m.state == MemState::Suggested)
            .count();
        if pending > 0 {
            out.push(Recommendation {
                key: "memorySuggestions".into(),
                kind: "int.rec.suggestions".into(),
                params: p([("n", pending.to_string())]),
                evidence: vec![ev(
                    "int.ev.suggested",
                    p([("n", pending.to_string())]),
                    pending as u32,
                    None,
                    None,
                )],
                route: Some("#/intelligence/memory".into()),
                priority: 35,
            });
        }
        for a in self.automation_proposals().into_iter().take(1) {
            out.push(Recommendation {
                key: a.key.clone(),
                kind: "int.rec.automation".into(),
                params: a.params.clone(),
                evidence: a.evidence.clone(),
                route: Some("#/intelligence/suggestions".into()),
                priority: 25,
            });
        }
        out.retain(|r| !dismissed.contains(&r.key));
        out.sort_by_key(|a| std::cmp::Reverse(a.priority));
        out.truncate(MAX_RECS);
        out
    }

    /// Same planned length in ≥ 3 completed sessions on ≥ 2 days within 14 days.
    fn repeated_focus_length(&self) -> Option<(u32, u32, f64, f64, u32)> {
        let now = (self.now)();
        let ss = self.src.sessions(now - 14.0 * DAY_MS, now);
        let mut m: BTreeMap<u32, Vec<&Session>> = BTreeMap::new();
        for s in ss.iter().filter(|s| s.state == "completed") {
            if let Some(pm) = s.planned_ms {
                m.entry((pm / 60_000.0).round() as u32).or_default().push(s);
            }
        }
        m.into_iter()
            .filter_map(|(min, v)| {
                let days: BTreeSet<i64> = v
                    .iter()
                    .map(|s| (self.day_start(s.started_at) / DAY_MS).round() as i64)
                    .collect();
                (v.len() >= 3 && days.len() >= 2 && min >= 5).then(|| {
                    let first = v.iter().map(|s| s.started_at).fold(f64::MAX, f64::min);
                    let last = v.iter().map(|s| s.started_at).fold(0.0, f64::max);
                    (min, v.len() as u32, first, last, days.len() as u32)
                })
            })
            .max_by_key(|x| x.1)
    }

    // ── automation proposals (drafts the user may build in Automations; never created or enabled here) ──
    pub fn automation_proposals(&self) -> Vec<AutomationProposal> {
        let s = self.settings();
        if !s.enabled || !s.recommendations {
            return vec![];
        }
        let now = (self.now)();
        let dismissed = self.dismissed();
        let Some(tl) = self.src.timeline(now - 14.0 * DAY_MS, now) else {
            return vec![];
        };
        let workflows = self.src.workflows();
        let mut by_ws: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();
        for e in tl.events.iter().filter(|e| e.lane == "workspace") {
            if let Some(w) = &e.workspace_id {
                by_ws
                    .entry((w.clone(), e.subject.clone()))
                    .or_default()
                    .push(e.start);
            }
        }
        let mut out = vec![];
        for ((wid, name), times) in by_ws {
            let days: BTreeSet<i64> = times
                .iter()
                .map(|t| (self.day_start(*t) / DAY_MS).round() as i64)
                .collect();
            if days.len() < 3 {
                continue;
            }
            // typical local hour (median) of the activations
            let off = self.src.utc_offset_min() as f64 * 60_000.0;
            let mut hours: Vec<u32> = times
                .iter()
                .map(|t| (((t + off).rem_euclid(DAY_MS)) / 3_600_000.0) as u32)
                .collect();
            hours.sort();
            let hour = hours[hours.len() / 2];
            let key = format!("autoWorkspace:{wid}");
            if dismissed.contains(&key)
                || workflows
                    .iter()
                    .any(|w| guard::fold(&w.name).contains(&guard::fold(&name)))
            {
                continue;
            }
            out.push(AutomationProposal {
                key,
                kind: "int.auto.workspaceRoutine".into(),
                params: p([
                    ("workspace", name.clone()),
                    ("hour", format!("{hour:02}:00")),
                    ("days", days.len().to_string()),
                ]),
                evidence: vec![ev(
                    "int.ev.workspaceRepeat",
                    p([
                        ("workspace", name.clone()),
                        ("days", days.len().to_string()),
                    ]),
                    times.len() as u32,
                    times.iter().cloned().reduce(f64::min),
                    times.iter().cloned().reduce(f64::max),
                )],
                trigger: format!("schedule {hour:02}:00 weekdays"),
                steps: vec![format!("activateWorkspace {wid}")],
            });
        }
        out.truncate(3);
        out
    }

    // ── memory suggestions (opt-in; evidence-based; inactive until approved) ──
    pub fn refresh_suggestions(&self) -> crate::engine::R<u32> {
        let s = self.settings();
        if !s.enabled || !s.suggestions {
            return Err(crate::engine::IntError::new(
                crate::engine::ErrKind::Off,
                "int.err.suggestionsOff",
            ));
        }
        let now = (self.now)();
        let all = self.load_all();
        let dismissed = self.dismissed();
        let pending = all
            .iter()
            .filter(|m| m.state == MemState::Suggested)
            .count();
        let projects = self.src.projects();
        let mut cands: Vec<Candidate> = vec![];
        // 1. the same AI provider for a project's tasks, ≥ 3 tasks on ≥ 2 days
        let tasks = self.src.ai_tasks();
        let mut by: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();
        for t in tasks.iter().filter(|t| now - t.created_at < 30.0 * DAY_MS) {
            if let Some(pid) = &t.project_id {
                by.entry((pid.clone(), t.provider.clone()))
                    .or_default()
                    .push(t.created_at);
            }
        }
        for ((pid, prov), times) in by {
            let days: BTreeSet<i64> = times
                .iter()
                .map(|t| (self.day_start(*t) / DAY_MS).round() as i64)
                .collect();
            let total = tasks
                .iter()
                .filter(|t| t.project_id.as_deref() == Some(pid.as_str()))
                .count();
            // a clear majority, not just "used once"
            if times.len() >= 3 && days.len() >= 2 && times.len() * 4 >= total * 3 {
                let name = projects
                    .iter()
                    .find(|x| x.id == pid)
                    .map(|x| x.name.clone())
                    .unwrap_or_default();
                cands.push((
                    format!("prov:{pid}:{prov}"),
                    Category::Preference,
                    format!("{name}: {prov}"),
                    Some(pid.clone()),
                    vec![ev(
                        "int.ev.providerRepeat",
                        p([("provider", prov.clone()), ("project", name)]),
                        times.len() as u32,
                        times.iter().cloned().reduce(f64::min),
                        times.iter().cloned().reduce(f64::max),
                    )],
                ));
            }
        }
        // 2. a repeated focus length
        if let Some((min, n, first, last, days)) = self.repeated_focus_length() {
            cands.push((
                format!("focus:{min}"),
                Category::Routine,
                format!("Focus: {min} min"),
                None,
                vec![ev(
                    "int.ev.focusLength",
                    p([("min", min.to_string()), ("days", days.to_string())]),
                    n,
                    Some(first),
                    Some(last),
                )],
            ));
        }
        // 3. a workspace used on ≥ 3 days
        if let Some(tl) = self.src.timeline(now - 14.0 * DAY_MS, now) {
            let mut ws: BTreeMap<String, (String, Vec<f64>)> = BTreeMap::new();
            for e in tl.events.iter().filter(|e| e.lane == "workspace") {
                if let Some(w) = &e.workspace_id {
                    ws.entry(w.clone())
                        .or_insert_with(|| (e.subject.clone(), vec![]))
                        .1
                        .push(e.start);
                }
            }
            for (wid, (name, times)) in ws {
                let days: BTreeSet<i64> = times
                    .iter()
                    .map(|t| (self.day_start(*t) / DAY_MS).round() as i64)
                    .collect();
                if days.len() >= 3 {
                    cands.push((
                        format!("ws:{wid}"),
                        Category::Routine,
                        format!("Workspace: {name}"),
                        None,
                        vec![ev(
                            "int.ev.workspaceRepeat",
                            p([
                                ("workspace", name.clone()),
                                ("days", days.len().to_string()),
                            ]),
                            times.len() as u32,
                            times.iter().cloned().reduce(f64::min),
                            times.iter().cloned().reduce(f64::max),
                        )],
                    ));
                }
            }
        }
        let mut added = 0u32;
        for (fp, cat, content, pid, evidence) in cands {
            if pending + added as usize >= MAX_SUGGESTED {
                break;
            }
            if dismissed.contains(&format!("sugg:{fp}"))
                || all
                    .iter()
                    .any(|m| m.fingerprint.as_deref() == Some(fp.as_str()))
            {
                continue;
            }
            // never a sensitive class, never instruction-like
            if guard::sensitive(&content).is_some() || guard::instruction_like(&content) {
                continue;
            }
            let m = Memory {
                id: crate::engine::new_id("mm"),
                category: cat,
                content,
                origin: Origin::Suggestion,
                source_ref: None,
                project_id: pid,
                state: MemState::Suggested,
                basis: "evidence".into(),
                evidence,
                enabled: false,
                pinned: false,
                assistant_use: false,
                retention: Retention::Keep,
                created_at: now,
                updated_at: now,
                flags: vec![],
                fingerprint: Some(fp),
            };
            self.insert_suggestion(&m)?;
            added += 1;
        }
        Ok(added)
    }

    // ── daily briefing ──
    pub fn briefing(&self) -> Briefing {
        let s = self.settings();
        let now = (self.now)();
        if !s.enabled {
            return Briefing {
                generated_at: now,
                name: None,
                priorities: vec![],
                personal_goals: vec![],
                projects: vec![],
                ai_pending: vec![],
                ai_awaiting: vec![],
                ai_done: vec![],
                focus_minutes_today: None,
                focus_goal_minutes: None,
                focus_now: None,
                open_items: 0,
                alerts: vec![],
                goals: vec![],
                next: vec![],
                empty: true,
            };
        }
        let prof = self.profile();
        let tasks = self.src.ai_tasks();
        let brief = |t: &AiTask| AiBrief {
            id: t.id.clone(),
            title: t.title.clone(),
            provider: t.provider.clone(),
            state: t.state.clone(),
            updated_at: t.updated_at,
        };
        let today = self.day_start(now);
        let sessions = self.src.sessions(today, now);
        let tl = self.src.timeline(today, now);
        let projects = self.continuity_list(3);
        let priorities: Vec<PlanItem> = self
            .src
            .day_plan()
            .into_iter()
            .map(|d| PlanItem {
                title: d.title,
                planned_min: d.planned_min,
                state: d.state,
                project_id: d.project_id,
            })
            .collect();
        let goals: Vec<GoalView> = self
            .goals()
            .into_iter()
            .filter(|g| !g.goal.archived && !g.goal.done)
            .take(4)
            .collect();
        let open_items = projects.iter().map(|c| c.plan.len() as u32).sum();
        let b = Briefing {
            generated_at: now,
            name: if s.personalization {
                prof.name.clone()
            } else {
                None
            },
            personal_goals: if s.personalization {
                prof.personal_goals.clone()
            } else {
                vec![]
            },
            priorities,
            ai_pending: tasks
                .iter()
                .filter(|t| is_active_ai(&t.state))
                .take(5)
                .map(brief)
                .collect(),
            ai_awaiting: tasks
                .iter()
                .filter(|t| t.state == "awaitingApproval")
                .take(5)
                .map(brief)
                .collect(),
            ai_done: tasks
                .iter()
                .filter(|t| t.state == "completed" && now - t.updated_at < DAY_MS)
                .take(5)
                .map(brief)
                .collect(),
            // unknown (None) when S was not running today — not zero
            focus_minutes_today: (tl.as_ref().is_some_and(|t| !t.coverage.is_empty())
                || !sessions.is_empty())
            .then(|| (sessions.iter().map(|s| s.active_ms).sum::<f64>() / 60_000.0).floor() as u32),
            focus_goal_minutes: self.src.focus_goal(),
            focus_now: self.src.focus_now(),
            open_items,
            alerts: self.src.alerts(),
            goals,
            next: self.recommendations().into_iter().take(3).collect(),
            projects,
            empty: false,
        };
        let empty = b.priorities.is_empty()
            && b.projects.is_empty()
            && b.ai_pending.is_empty()
            && b.ai_awaiting.is_empty()
            && b.ai_done.is_empty()
            && b.goals.is_empty()
            && b.next.is_empty()
            && b.personal_goals.is_empty();
        Briefing { empty, ..b }
    }

    // ── context for the Assistant ──
    /// Minimal, relevant, bounded context for one request: the profile's answer preferences, approved memories that
    /// match the request (project-scoped ones only for that project), with sources. Instruction-like and
    /// Assistant-excluded memories are withheld. Nothing here goes to an external model in Phase 18.
    pub fn context(&self, query: &str, project_id: Option<&str>, budget: u32) -> ContextPack {
        let s = self.settings();
        let budget = budget.clamp(200, 6000);
        if !s.enabled || !s.personalization || !s.assistant_memory {
            return ContextPack {
                items: vec![],
                chars: 0,
                budget,
                withheld: 0,
                external_allowed: false,
            };
        }
        let now = (self.now)();
        let toks = guard::tokens(query);
        let mut items: Vec<ContextItem> = vec![];
        let prof = self.profile();
        let mut pref = vec![];
        if let Some(l) = &prof.language {
            pref.push(format!("language={l}"));
        }
        if let Some(a) = &prof.answer_length {
            pref.push(format!("answers={a}"));
        }
        if !pref.is_empty() {
            items.push(ContextItem {
                kind: "profile".into(),
                text: pref.join("; "),
                source: None,
                memory_id: None,
                stale: false,
                score: 1000,
            });
        }
        let mut withheld = 0u32;
        let mut cands: Vec<(u32, &Memory)> = vec![];
        let all = self.load_all();
        for m in all
            .iter()
            .filter(|m| m.state == MemState::Active && m.enabled)
        {
            // a project memory belongs to its project only
            if m.project_id.is_some() && m.project_id.as_deref() != project_id {
                continue;
            }
            let mut score = relevance(m, &toks);
            if m.project_id.is_some()
                && score == 0
                && matches!(
                    m.category,
                    Category::ProjectDecision | Category::Convention | Category::NextStep
                )
            {
                score = 4;
            }
            if score == 0 && m.category == Category::AssistantPreference {
                score = 5;
            }
            if score == 0 {
                continue;
            }
            if !m.assistant_use || m.flags.iter().any(|f| f == "instructionLike") {
                withheld += 1;
                continue;
            }
            cands.push((score + if m.project_id.is_some() { 2 } else { 0 }, m));
        }
        cands.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then(b.1.updated_at.total_cmp(&a.1.updated_at))
        });
        let mut chars: u32 = items.iter().map(|i| i.text.chars().count() as u32).sum();
        for (score, m) in cands {
            let n = m.content.chars().count() as u32;
            if items.len() >= CONTEXT_MAX_ITEMS || chars + n > budget {
                withheld += 1;
                continue;
            }
            chars += n;
            let kind = match (m.category, m.project_id.is_some()) {
                (Category::ProjectDecision, _) => "projectDecision",
                (_, true) => "projectMemory",
                _ => "userPreference",
            };
            items.push(ContextItem {
                kind: kind.into(),
                text: m.content.clone(),
                source: m.source_ref.clone(),
                memory_id: Some(m.id.clone()),
                stale: now - m.updated_at > STALE_DAYS * DAY_MS,
                score,
            });
        }
        ContextPack {
            items,
            chars,
            budget,
            withheld,
            external_allowed: false,
        }
    }

    /// The Assistant's "what do you know about me / about project X" (explicit request; approved memories only).
    pub fn recall(
        &self,
        project_id: Option<&str>,
        query: Option<&str>,
        limit: u32,
    ) -> Vec<MemoryView> {
        if !self.active() || !self.settings().assistant_memory {
            return vec![];
        }
        let f = MemFilter {
            query: query.map(str::to_owned),
            match_all: false,
            category: None,
            project_id: project_id.map(str::to_owned),
            state: Some(MemState::Active),
            include_disabled: false,
            limit,
        };
        self.list(&f)
            .into_iter()
            .filter(|v| {
                v.memory.assistant_use && (project_id.is_some() || v.memory.project_id.is_none())
            })
            .collect()
    }
}

/// YYYY-MM-DD of a UTC ms instant in local time.
pub(crate) fn day_key(t: f64, offset_min: i32) -> String {
    let days = ((t + offset_min as f64 * 60_000.0) / DAY_MS).floor() as i64;
    civil(days)
}

fn add_days(day: &str, n: i64) -> String {
    let y: i64 = day[0..4].parse().unwrap_or(1970);
    let m: i64 = day[5..7].parse().unwrap_or(1);
    let d: i64 = day[8..10].parse().unwrap_or(1);
    civil(days_from_civil(y, m, d) + n)
}

// Howard Hinnant's civil-date algorithms (days since 1970-01-01)
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
fn civil(z: i64) -> String {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}
