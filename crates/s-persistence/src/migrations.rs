//! Forward-only schema migrations, tracked with `PRAGMA user_version` + `schema_migrations`.
//! Rules: one transaction per step; an existing database is backed up (VACUUM INTO) before its first
//! upgrade; a database written by a newer S is refused (never downgraded) and left untouched.
use crate::error::{OpenReport, PersistError, now_ms};
use rusqlite::{Connection, params};
use std::path::Path;

/// v1 (Phase 02): application metadata, the validated preference document, window geometry and
/// keyed local state (scope `user` = real user state such as the Focus timer; `demo` = prototype fixtures).
/// No tables for future modules are created ahead of their phase.
const MIGRATIONS: &[(i64, &str)] = &[
    (
        1,
        "CREATE TABLE schema_migrations (
        version     INTEGER PRIMARY KEY,
        applied_at  INTEGER NOT NULL,
        app_version TEXT    NOT NULL
     );
     CREATE TABLE app_meta (
        key        TEXT PRIMARY KEY,
        value      TEXT    NOT NULL,
        updated_at INTEGER NOT NULL
     ) WITHOUT ROWID;
     CREATE TABLE preferences (
        id             INTEGER PRIMARY KEY CHECK (id = 1),
        schema_version INTEGER NOT NULL,
        document       TEXT    NOT NULL CHECK (json_valid(document)),
        updated_at     INTEGER NOT NULL
     );
     CREATE TABLE window_state (
        label      TEXT PRIMARY KEY,
        x          INTEGER NOT NULL,
        y          INTEGER NOT NULL,
        width      INTEGER NOT NULL CHECK (width > 0),
        height     INTEGER NOT NULL CHECK (height > 0),
        maximized  INTEGER NOT NULL CHECK (maximized IN (0, 1)),
        monitor    TEXT,
        scale      REAL    NOT NULL DEFAULT 1.0,
        updated_at INTEGER NOT NULL
     ) WITHOUT ROWID;
     CREATE TABLE local_state (
        key        TEXT PRIMARY KEY,
        scope      TEXT    NOT NULL CHECK (scope IN ('user', 'demo')),
        value      TEXT    NOT NULL,
        updated_at INTEGER NOT NULL
     ) WITHOUT ROWID;",
    ),
    (
        2,
        // v2 (Phase 03): downsampled system metric history (never raw per-second samples, never personal
        // content) and a bounded security audit log (permission changes, history clears, access failures).
        "CREATE TABLE metric_history (
        metric TEXT    NOT NULL,
        res_s  INTEGER NOT NULL CHECK (res_s > 0),
        bucket INTEGER NOT NULL,
        avg    REAL    NOT NULL,
        min    REAL    NOT NULL,
        max    REAL    NOT NULL,
        n      INTEGER NOT NULL CHECK (n > 0),
        PRIMARY KEY (metric, res_s, bucket)
     ) WITHOUT ROWID;
     CREATE TABLE audit_log (
        id      INTEGER PRIMARY KEY AUTOINCREMENT,
        at      INTEGER NOT NULL,
        kind    TEXT    NOT NULL,
        subject TEXT    NOT NULL,
        detail  TEXT    NOT NULL DEFAULT ''
     );",
    ),
    (
        3,
        // v3 (Phase 04): user-granted project discovery roots and S's own project records. Removing a root or a
        // project deletes only these rows (never files). `scan` holds the detection result as JSON (technologies,
        // components, manifest names, README summary); user fields (favourite, notes, …) survive rescans.
        "CREATE TABLE project_roots (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        path        TEXT    NOT NULL UNIQUE COLLATE NOCASE,
        kind        TEXT    NOT NULL CHECK (kind IN ('single', 'parent')),
        added_at    INTEGER NOT NULL,
        last_scan   INTEGER,
        last_result TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(last_result))
     );
     CREATE TABLE projects (
        id               TEXT    PRIMARY KEY,
        root_id          INTEGER NOT NULL REFERENCES project_roots(id) ON DELETE CASCADE,
        path             TEXT    NOT NULL UNIQUE COLLATE NOCASE,
        name             TEXT    NOT NULL,
        scan             TEXT    NOT NULL CHECK (json_valid(scan)),
        status           TEXT    NOT NULL,
        favorite         INTEGER NOT NULL DEFAULT 0 CHECK (favorite IN (0, 1)),
        archived         INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
        hidden           INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
        category         TEXT    NOT NULL DEFAULT '',
        notes            TEXT    NOT NULL DEFAULT '',
        launch           TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(launch)),
        first_seen       INTEGER NOT NULL,
        last_scan        INTEGER NOT NULL,
        last_interaction INTEGER
     );
     CREATE INDEX projects_root ON projects(root_id);",
    ),
    (
        4,
        // v4 (Phase 05): workspaces (S's own records — deleting one never touches apps, projects or files),
        // user-selected applications (vetted path + confirmed fingerprint), window-layout snapshots (app ids,
        // geometry, monitor — never titles, documents or content) and a bounded activation history (S's own
        // activations only; no general activity tracking). `project_id` is a soft link: removing a project keeps the
        // workspace and shows the link as missing.
        "CREATE TABLE workspaces (
        id             TEXT    PRIMARY KEY,
        name           TEXT    NOT NULL,
        description    TEXT    NOT NULL DEFAULT '',
        category       TEXT    NOT NULL,
        project_id     TEXT,
        favorite       INTEGER NOT NULL DEFAULT 0 CHECK (favorite IN (0, 1)),
        archived       INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
        spec           TEXT    NOT NULL CHECK (json_valid(spec)),
        revision       INTEGER NOT NULL DEFAULT 1,
        created_at     INTEGER NOT NULL,
        updated_at     INTEGER NOT NULL,
        last_activated INTEGER,
        last_result    TEXT
     );
     CREATE TABLE custom_apps (
        id       TEXT    PRIMARY KEY,
        name     TEXT    NOT NULL,
        path     TEXT    NOT NULL UNIQUE COLLATE NOCASE,
        size     INTEGER NOT NULL,
        mtime    INTEGER NOT NULL,
        added_at INTEGER NOT NULL
     );
     CREATE TABLE workspace_snapshots (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        workspace_id TEXT    NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
        name         TEXT    NOT NULL,
        created_at   INTEGER NOT NULL,
        data         TEXT    NOT NULL CHECK (json_valid(data))
     );
     CREATE TABLE workspace_activations (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        workspace_id TEXT    NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
        kind         TEXT    NOT NULL CHECK (kind IN ('activate', 'restore')),
        started_at   INTEGER NOT NULL,
        finished_at  INTEGER NOT NULL,
        result       TEXT    NOT NULL,
        steps        TEXT    NOT NULL CHECK (json_valid(steps))
     );
     CREATE INDEX workspace_snapshots_ws ON workspace_snapshots(workspace_id);
     CREATE INDEX workspace_activations_ws ON workspace_activations(workspace_id, started_at);",
    ),
    (
        5,
        // v5 (Phase 06): user-granted storage scan roots (a folder picked in the native dialog, a volume the user
        // chose, or a registered project addressed by its id) and bounded scan summaries. A summary holds totals,
        // top-level folders, categories, developer artifacts and per-project sizes — never a per-file index.
        // Volume capacity history is sampled at most every few hours. All rows are S's own records: deleting them
        // never touches files.
        "CREATE TABLE storage_roots (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        path       TEXT    NOT NULL UNIQUE COLLATE NOCASE,
        kind       TEXT    NOT NULL CHECK (kind IN ('folder', 'volume', 'project')),
        project_id TEXT,
        added_at   INTEGER NOT NULL
     );
     CREATE TABLE storage_scans (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        root_id     INTEGER NOT NULL REFERENCES storage_roots(id) ON DELETE CASCADE,
        started_at  INTEGER NOT NULL,
        finished_at INTEGER NOT NULL,
        state       TEXT    NOT NULL,
        logical     INTEGER NOT NULL,
        allocated   INTEGER,
        files       INTEGER NOT NULL,
        dirs        INTEGER NOT NULL,
        summary     TEXT    NOT NULL CHECK (json_valid(summary))
     );
     CREATE INDEX storage_scans_root ON storage_scans(root_id, started_at);
     CREATE TABLE storage_volume_history (
        volume TEXT    NOT NULL,
        at     INTEGER NOT NULL,
        total  INTEGER NOT NULL CHECK (total >= 0),
        free   INTEGER NOT NULL CHECK (free >= 0),
        PRIMARY KEY (volume, at)
     ) WITHOUT ROWID;",
    ),
    (
        6,
        // v6 (Phase 07): AI Center. Provider preferences (observe / connect), observed session metadata, a bounded
        // event history and privacy settings. Only metadata is stored: provider id, the provider's own opaque
        // session id, state, timestamps, a matched S project id, a department and a short event kind/detail
        // (event name, tool name, notification type). Never prompts, responses, tool input/output, file contents,
        // paths, transcripts or credentials.
        "CREATE TABLE ai_provider_prefs (
        provider   TEXT    PRIMARY KEY,
        observe    INTEGER NOT NULL DEFAULT 0 CHECK (observe IN (0, 1)),
        connect    INTEGER NOT NULL DEFAULT 0 CHECK (connect IN (0, 1)),
        updated_at INTEGER NOT NULL
     );
     CREATE TABLE ai_sessions (
        id               TEXT    PRIMARY KEY,
        provider         TEXT    NOT NULL,
        provider_session TEXT,
        project_id       TEXT,
        dept             TEXT,
        state            TEXT    NOT NULL,
        user_state       TEXT,
        evidence         TEXT    NOT NULL,
        first_seen       INTEGER NOT NULL,
        started_at       INTEGER,
        last_event       INTEGER NOT NULL,
        ended_at         INTEGER,
        events           INTEGER NOT NULL DEFAULT 0,
        UNIQUE (provider, provider_session)
     );
     CREATE INDEX ai_sessions_last ON ai_sessions(last_event);
     CREATE TABLE ai_events (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        session_id TEXT    NOT NULL REFERENCES ai_sessions(id) ON DELETE CASCADE,
        at         INTEGER NOT NULL,
        kind       TEXT    NOT NULL CHECK (length(kind) <= 40),
        detail     TEXT    CHECK (detail IS NULL OR length(detail) <= 64)
     );
     CREATE INDEX ai_events_at ON ai_events(at);
     CREATE INDEX ai_events_session ON ai_events(session_id, at);
     CREATE TABLE ai_settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL CHECK (length(value) <= 64)
     ) WITHOUT ROWID;",
    ),
    (
        7,
        // v7 (Phase 08): Knowledge records the user authors or grants — content-access sources, personal notes,
        // tags and user-made links. No document text lives here: extracted text and the full-text index are
        // derived data in the separate `knowledge-index.db` (attached as `kx`), so backups of this database never
        // carry document content and revoking a source removes its content with the index rows.
        "CREATE TABLE knowledge_sources (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        kind         TEXT    NOT NULL CHECK (kind IN ('file', 'folder', 'project')),
        path         TEXT    NOT NULL COLLATE NOCASE,
        project_id   TEXT,
        scope        TEXT    NOT NULL CHECK (scope IN ('file', 'folder', 'projectDocs', 'projectAll')),
        added_at     INTEGER NOT NULL,
        last_indexed INTEGER,
        last_result  TEXT    CHECK (last_result IS NULL OR length(last_result) <= 24),
        UNIQUE (path, scope)
     );
     CREATE TABLE knowledge_notes (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        title      TEXT    NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
        body       TEXT    NOT NULL CHECK (length(body) <= 200000),
        project_id TEXT,
        favorite   INTEGER NOT NULL DEFAULT 0 CHECK (favorite IN (0, 1)),
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
     );
     CREATE INDEX knowledge_notes_project ON knowledge_notes(project_id);
     CREATE TABLE knowledge_tags (
        id   INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT    NOT NULL UNIQUE COLLATE NOCASE CHECK (length(name) BETWEEN 1 AND 40)
     );
     CREATE TABLE knowledge_note_tags (
        note_id INTEGER NOT NULL REFERENCES knowledge_notes(id) ON DELETE CASCADE,
        tag_id  INTEGER NOT NULL REFERENCES knowledge_tags(id) ON DELETE CASCADE,
        PRIMARY KEY (note_id, tag_id)
     ) WITHOUT ROWID;
     CREATE TABLE knowledge_doc_tags (
        source_id INTEGER NOT NULL REFERENCES knowledge_sources(id) ON DELETE CASCADE,
        rel_path  TEXT    NOT NULL COLLATE NOCASE,
        tag_id    INTEGER NOT NULL REFERENCES knowledge_tags(id) ON DELETE CASCADE,
        PRIMARY KEY (source_id, rel_path, tag_id)
     ) WITHOUT ROWID;
     CREATE TABLE knowledge_links (
        id            INTEGER PRIMARY KEY AUTOINCREMENT,
        note_id       INTEGER NOT NULL REFERENCES knowledge_notes(id) ON DELETE CASCADE,
        target_note   INTEGER REFERENCES knowledge_notes(id) ON DELETE CASCADE,
        target_source INTEGER REFERENCES knowledge_sources(id) ON DELETE CASCADE,
        target_path   TEXT    COLLATE NOCASE,
        created_at    INTEGER NOT NULL,
        CHECK ((target_note IS NOT NULL AND target_source IS NULL AND target_path IS NULL)
            OR (target_note IS NULL AND target_source IS NOT NULL AND target_path IS NOT NULL)),
        CHECK (target_note IS NULL OR target_note <> note_id)
     );
     CREATE UNIQUE INDEX knowledge_links_unique
        ON knowledge_links(note_id, ifnull(target_note, 0), ifnull(target_source, 0), ifnull(target_path, ''));",
    ),
    (
        8,
        // v8 (Phase 09): Automation — workflow definitions (typed JSON re-validated on every read), a bounded
        // revision log, execution history (runs + per-node results, bounded) and trigger state. Approval tokens
        // are never stored. History rows hold ids, states, error categories and i18n note keys only — no document
        // content, prompts, credentials, paths or process details.
        "CREATE TABLE automation_workflows (
        id          TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'wf%'),
        name        TEXT    NOT NULL CHECK (length(name) BETWEEN 1 AND 60),
        description TEXT    NOT NULL CHECK (length(description) <= 200),
        enabled     INTEGER NOT NULL CHECK (enabled IN (0, 1)),
        version     INTEGER NOT NULL CHECK (version >= 1),
        schema      INTEGER NOT NULL,
        template    TEXT    CHECK (template IS NULL OR length(template) <= 32),
        definition  TEXT    NOT NULL CHECK (length(definition) <= 131072),
        created_at  INTEGER NOT NULL,
        updated_at  INTEGER NOT NULL
     );
     CREATE TABLE automation_revisions (
        workflow_id TEXT    NOT NULL REFERENCES automation_workflows(id) ON DELETE CASCADE,
        version     INTEGER NOT NULL,
        definition  TEXT    NOT NULL CHECK (length(definition) <= 131072),
        saved_at    INTEGER NOT NULL,
        PRIMARY KEY (workflow_id, version)
     ) WITHOUT ROWID;
     CREATE TABLE automation_runs (
        id               TEXT    PRIMARY KEY CHECK (length(id) = 19 AND id LIKE 'run%'),
        workflow_id      TEXT    NOT NULL,
        workflow_version INTEGER NOT NULL,
        workflow_name    TEXT    NOT NULL CHECK (length(workflow_name) <= 60),
        origin           TEXT    NOT NULL CHECK (origin IN ('manual', 'trigger')),
        trigger_kind     TEXT    NOT NULL CHECK (length(trigger_kind) <= 32),
        evidence         TEXT    NOT NULL CHECK (length(evidence) <= 16),
        status           TEXT    NOT NULL CHECK (length(status) <= 24),
        started_at       INTEGER NOT NULL,
        ended_at         INTEGER,
        error            TEXT    CHECK (error IS NULL OR length(error) <= 24)
     );
     CREATE INDEX automation_runs_wf ON automation_runs(workflow_id, started_at);
     CREATE INDEX automation_runs_at ON automation_runs(started_at);
     CREATE TABLE automation_steps (
        run_id     TEXT    NOT NULL REFERENCES automation_runs(id) ON DELETE CASCADE,
        seq        INTEGER NOT NULL,
        node_id    TEXT    NOT NULL CHECK (length(node_id) <= 24),
        spec       TEXT    NOT NULL CHECK (length(spec) <= 32),
        started_at INTEGER NOT NULL,
        ended_at   INTEGER,
        result     TEXT    CHECK (result IS NULL OR length(result) <= 16),
        error      TEXT    CHECK (error IS NULL OR length(error) <= 24),
        approval   TEXT    NOT NULL CHECK (length(approval) <= 16),
        evidence   TEXT    CHECK (evidence IS NULL OR length(evidence) <= 24),
        note       TEXT    CHECK (note IS NULL OR length(note) <= 64),
        PRIMARY KEY (run_id, seq)
     ) WITHOUT ROWID;
     CREATE TABLE automation_trigger_state (
        workflow_id TEXT    PRIMARY KEY REFERENCES automation_workflows(id) ON DELETE CASCADE,
        last_fired  INTEGER,
        day         INTEGER NOT NULL DEFAULT 0,
        fired_today INTEGER NOT NULL DEFAULT 0,
        missed      INTEGER NOT NULL DEFAULT 0
     );",
    ),
    (
        9,
        // v9 (Phase 10): Timeline & Focus. Activity events S itself observed (only events without a history table of
        // their own: project opened, knowledge indexed, system warning) with a unique idempotency key; native Focus
        // sessions with their work / break / pause / gap intervals (UTC ms); daily goals and small day plans; S's
        // own run time (coverage: "not observed" is never shown as zero); optional foreground-app intervals (off by
        // default; application id only — never window titles, documents, URLs, input or screen content); settings.
        "CREATE TABLE activity_events (
        id           TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'ev%'),
        kind         TEXT    NOT NULL CHECK (length(kind) BETWEEN 1 AND 32),
        source       TEXT    NOT NULL CHECK (length(source) BETWEEN 1 AND 16),
        at           INTEGER NOT NULL,
        duration_ms  INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
        project_id   TEXT    CHECK (project_id IS NULL OR length(project_id) <= 24),
        workspace_id TEXT    CHECK (workspace_id IS NULL OR length(workspace_id) <= 24),
        session_id   TEXT    CHECK (session_id IS NULL OR length(session_id) <= 40),
        evidence     TEXT    NOT NULL CHECK (length(evidence) <= 16),
        confidence   TEXT    NOT NULL CHECK (confidence IN ('verified', 'observed', 'reported')),
        subject      TEXT    NOT NULL CHECK (length(subject) <= 160),
        dedup        TEXT    NOT NULL UNIQUE CHECK (length(dedup) BETWEEN 1 AND 96)
     );
     CREATE INDEX activity_events_at ON activity_events(at);
     CREATE TABLE focus_sessions (
        id               TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'fs%'),
        mode             TEXT    NOT NULL CHECK (mode IN ('pomodoro', 'deep', 'extended', 'custom', 'open')),
        project_id       TEXT    CHECK (project_id IS NULL OR length(project_id) <= 24),
        workspace_id     TEXT    CHECK (workspace_id IS NULL OR length(workspace_id) <= 24),
        plan_id          TEXT    CHECK (plan_id IS NULL OR length(plan_id) = 18),
        planned_ms       INTEGER CHECK (planned_ms IS NULL OR planned_ms > 0),
        break_planned_ms INTEGER CHECK (break_planned_ms IS NULL OR break_planned_ms >= 0),
        started_at       INTEGER NOT NULL,
        ended_at         INTEGER,
        active_ms        INTEGER NOT NULL DEFAULT 0 CHECK (active_ms >= 0),
        break_ms         INTEGER NOT NULL DEFAULT 0 CHECK (break_ms >= 0),
        state            TEXT    NOT NULL CHECK (state IN ('running', 'paused', 'break', 'completed', 'cancelled', 'interrupted')),
        note             TEXT    NOT NULL DEFAULT '' CHECK (length(note) <= 500),
        last_seen        INTEGER NOT NULL
     );
     CREATE INDEX focus_sessions_start ON focus_sessions(started_at);
     CREATE TABLE focus_intervals (
        session_id TEXT    NOT NULL REFERENCES focus_sessions(id) ON DELETE CASCADE,
        seq        INTEGER NOT NULL,
        kind       TEXT    NOT NULL CHECK (kind IN ('work', 'break', 'pause', 'gap')),
        start_at   INTEGER NOT NULL,
        end_at     INTEGER CHECK (end_at IS NULL OR end_at >= start_at),
        reason     TEXT    CHECK (reason IS NULL OR length(reason) <= 16),
        PRIMARY KEY (session_id, seq)
     ) WITHOUT ROWID;
     CREATE TABLE focus_goals (
        day     TEXT    PRIMARY KEY CHECK (length(day) = 10),
        minutes INTEGER NOT NULL CHECK (minutes BETWEEN 0 AND 960)
     );
     CREATE TABLE focus_plans (
        id           TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'pl%'),
        day          TEXT    NOT NULL CHECK (length(day) = 10),
        title        TEXT    NOT NULL CHECK (length(title) <= 80),
        start_at     INTEGER,
        planned_min  INTEGER NOT NULL CHECK (planned_min BETWEEN 5 AND 480),
        mode         TEXT    NOT NULL CHECK (mode IN ('pomodoro', 'deep', 'extended', 'custom', 'open')),
        project_id   TEXT    CHECK (project_id IS NULL OR length(project_id) <= 24),
        workspace_id TEXT    CHECK (workspace_id IS NULL OR length(workspace_id) <= 24),
        state        TEXT    NOT NULL CHECK (state IN ('planned', 'done', 'cancelled')),
        session_id   TEXT    CHECK (session_id IS NULL OR length(session_id) = 18),
        created_at   INTEGER NOT NULL
     );
     CREATE INDEX focus_plans_day ON focus_plans(day);
     CREATE TABLE activity_uptime (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        start_at   INTEGER NOT NULL,
        last_seen  INTEGER NOT NULL CHECK (last_seen >= start_at),
        end_reason TEXT    CHECK (end_reason IS NULL OR end_reason IN ('exit', 'gap'))
     );
     CREATE INDEX activity_uptime_start ON activity_uptime(start_at);
     CREATE TABLE app_intervals (
        id       INTEGER PRIMARY KEY AUTOINCREMENT,
        app      TEXT    NOT NULL CHECK (length(app) BETWEEN 1 AND 24),
        start_at INTEGER NOT NULL,
        end_at   INTEGER NOT NULL CHECK (end_at >= start_at)
     );
     CREATE INDEX app_intervals_start ON app_intervals(start_at);
     CREATE TABLE activity_settings (
        key   TEXT PRIMARY KEY CHECK (key IN ('app_tracking', 'retention_days', 'daily_goal_min')),
        value TEXT NOT NULL CHECK (length(value) <= 16)
     );",
    ),
    (
        10,
        // v10 (Phase 11): S Assistant. Conversations are stored only when the user keeps history on (default on,
        // visible switch; "chat without saving" is per conversation). Messages hold the visible text and a small JSON
        // `meta` (sources, tool names + outcomes, plan status) — never credentials, authorization headers or raw
        // tool payloads. Settings are small typed values (no API keys: those live in Windows Credential Manager).
        "CREATE TABLE assistant_conversations (
        id         TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'cv%'),
        title      TEXT    NOT NULL CHECK (length(title) <= 120),
        provider   TEXT    NOT NULL CHECK (length(provider) BETWEEN 1 AND 24),
        project_id TEXT    CHECK (project_id IS NULL OR length(project_id) <= 24),
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
     );
     CREATE INDEX assistant_conversations_updated ON assistant_conversations(updated_at);
     CREATE TABLE assistant_messages (
        conversation_id TEXT    NOT NULL REFERENCES assistant_conversations(id) ON DELETE CASCADE,
        seq             INTEGER NOT NULL CHECK (seq >= 0),
        role            TEXT    NOT NULL CHECK (role IN ('user', 'assistant', 'tool', 'notice')),
        text            TEXT    NOT NULL CHECK (length(text) <= 32000),
        meta            TEXT    NOT NULL DEFAULT '{}' CHECK (length(meta) <= 16000),
        at              INTEGER NOT NULL,
        PRIMARY KEY (conversation_id, seq)
     );
     CREATE TABLE assistant_settings (
        key   TEXT PRIMARY KEY CHECK (length(key) BETWEEN 1 AND 32),
        value TEXT NOT NULL CHECK (length(value) <= 400)
     );",
    ),
    (
        11,
        // v11 (Phase 15): AI task orchestration. Records are typed JSON documents validated by `s-orchestrator` on
        // every read (bounded sizes here). Approval tokens are never stored — only the digest of what was approved,
        // so a restart cannot resume an approval. No credentials, transcripts or raw tool input/output (an opt-in
        // bounded event log may sit inside `orch_results.json` when the user turns it on).
        "CREATE TABLE orch_agents (
        id         TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'ag%'),
        json       TEXT    NOT NULL CHECK (length(json) <= 8000),
        updated_at INTEGER NOT NULL
     );
     CREATE TABLE orch_teams (
        id         TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'tm%'),
        json       TEXT    NOT NULL CHECK (length(json) <= 8000),
        updated_at INTEGER NOT NULL
     );
     CREATE TABLE orch_tasks (
        id         TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'tk%'),
        project_id TEXT    CHECK (project_id IS NULL OR length(project_id) <= 24),
        provider   TEXT    NOT NULL CHECK (length(provider) BETWEEN 1 AND 24),
        state      TEXT    NOT NULL CHECK (length(state) BETWEEN 1 AND 24),
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        started_at INTEGER,
        json       TEXT    NOT NULL CHECK (length(json) <= 64000)
     );
     CREATE INDEX orch_tasks_updated ON orch_tasks(updated_at);
     CREATE INDEX orch_tasks_started ON orch_tasks(started_at);
     CREATE TABLE orch_task_deps (
        task_id TEXT NOT NULL REFERENCES orch_tasks(id) ON DELETE CASCADE,
        dep_id  TEXT NOT NULL CHECK (length(dep_id) = 18 AND dep_id LIKE 'tk%'),
        kind    TEXT NOT NULL CHECK (kind IN ('afterSuccess', 'afterFailure')),
        PRIMARY KEY (task_id, dep_id)
     );
     CREATE TABLE orch_results (
        task_id TEXT    PRIMARY KEY REFERENCES orch_tasks(id) ON DELETE CASCADE,
        json    TEXT    NOT NULL CHECK (length(json) <= 300000),
        at      INTEGER NOT NULL
     );
     CREATE TABLE orch_workspaces (
        task_id    TEXT    PRIMARY KEY REFERENCES orch_tasks(id) ON DELETE CASCADE,
        project_id TEXT    NOT NULL CHECK (length(project_id) <= 24),
        dir        TEXT    NOT NULL CHECK (length(dir) BETWEEN 1 AND 400),
        branch     TEXT    NOT NULL CHECK (branch LIKE 's-task/%' AND length(branch) <= 80),
        base       TEXT    NOT NULL CHECK (length(base) IN (40, 64)),
        created_at INTEGER NOT NULL
     );
     CREATE TABLE orch_settings (
        key   TEXT PRIMARY KEY CHECK (length(key) BETWEEN 1 AND 32),
        value TEXT NOT NULL CHECK (length(value) <= 400)
     );",
    ),
    (
        12,
        // v12 (Phase 18): Personal Intelligence. Only what the user wrote or approved, plus S's own suggestions
        // (pending until approved). Records are typed JSON documents validated by `s-intelligence` on every read;
        // hard size caps here. The history keeps actions and times only, never the content. No credentials, audio,
        // clipboard, transcripts or document bodies. Additive tables only: an older S ignores them.
        "CREATE TABLE intel_memories (
        id         TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'mm%'),
        category   TEXT    NOT NULL CHECK (length(category) BETWEEN 1 AND 24),
        state      TEXT    NOT NULL CHECK (state IN ('active', 'suggested')),
        project_id TEXT    CHECK (project_id IS NULL OR length(project_id) <= 24),
        updated_at INTEGER NOT NULL,
        json       TEXT    NOT NULL CHECK (length(json) <= 8000)
     );
     CREATE INDEX intel_memories_project ON intel_memories(project_id);
     CREATE TABLE intel_history (
        seq       INTEGER PRIMARY KEY AUTOINCREMENT,
        memory_id TEXT    NOT NULL CHECK (length(memory_id) = 18),
        action    TEXT    NOT NULL CHECK (length(action) BETWEEN 1 AND 24),
        at        INTEGER NOT NULL
     );
     CREATE TABLE intel_goals (
        id         TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'gl%'),
        json       TEXT    NOT NULL CHECK (length(json) <= 8000),
        updated_at INTEGER NOT NULL
     );
     CREATE TABLE intel_dismissals (
        key      TEXT    PRIMARY KEY CHECK (length(key) BETWEEN 1 AND 120),
        until_at INTEGER NOT NULL,
        count    INTEGER NOT NULL DEFAULT 1
     );
     CREATE TABLE intel_settings (
        key   TEXT PRIMARY KEY CHECK (length(key) BETWEEN 1 AND 32),
        value TEXT NOT NULL CHECK (length(value) <= 12000)
     );",
    ),
    (
        13,
        // v13 (Phase 25): Web Intelligence. A research is one typed JSON document validated by `s-research` on every
        // read (plan, sources' metadata, short quotes, report, notes); extracted page text is kept apart so it can be
        // turned off, cleared and left out of backups. No API keys, cookies, provider payloads or search results of a
        // provider whose terms forbid storing them. Additive tables only: an older S ignores them.
        "CREATE TABLE research_collections (
        id         TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'rc%'),
        project_id TEXT    CHECK (project_id IS NULL OR length(project_id) <= 24),
        updated_at INTEGER NOT NULL,
        json       TEXT    NOT NULL CHECK (length(json) <= 40000)
     );
     CREATE TABLE research_sessions (
        id            TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'rs%'),
        collection_id TEXT    CHECK (collection_id IS NULL OR (length(collection_id) = 18 AND collection_id LIKE 'rc%')),
        project_id    TEXT    CHECK (project_id IS NULL OR length(project_id) <= 24),
        mode          TEXT    NOT NULL CHECK (length(mode) BETWEEN 1 AND 16),
        stage         TEXT    NOT NULL CHECK (length(stage) BETWEEN 1 AND 24),
        created_at    INTEGER NOT NULL,
        updated_at    INTEGER NOT NULL,
        summary       TEXT    NOT NULL CHECK (length(summary) <= 4000),
        json          TEXT    NOT NULL CHECK (length(json) <= 1500000)
     );
     CREATE INDEX research_sessions_updated ON research_sessions(updated_at);
     CREATE INDEX research_sessions_collection ON research_sessions(collection_id);
     CREATE INDEX research_sessions_project ON research_sessions(project_id);
     CREATE TABLE research_texts (
        session_id TEXT NOT NULL REFERENCES research_sessions(id) ON DELETE CASCADE,
        source_id  TEXT NOT NULL CHECK (length(source_id) BETWEEN 2 AND 4 AND source_id LIKE 'S%'),
        text       TEXT NOT NULL CHECK (length(text) <= 130000),
        PRIMARY KEY (session_id, source_id)
     );
     CREATE TABLE research_settings (
        key   TEXT PRIMARY KEY CHECK (length(key) BETWEEN 1 AND 32),
        value TEXT NOT NULL CHECK (length(value) <= 4000)
     );",
    ),
    (
        14,
        // v14 (Phase 26): Session Studio. A session is one typed JSON document of references validated by `s-session`
        // on every read; revisions are bounded copies of that document; the restore journal holds step states only.
        // No window titles, terminal output, cookies, tokens or file contents. Additive tables only.
        "CREATE TABLE work_sessions (
        id            TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'se%'),
        project_id    TEXT    CHECK (project_id IS NULL OR length(project_id) <= 64),
        favorite      INTEGER NOT NULL CHECK (favorite IN (0, 1)),
        archived      INTEGER NOT NULL CHECK (archived IN (0, 1)),
        template      INTEGER NOT NULL CHECK (template IN (0, 1)),
        revision      INTEGER NOT NULL CHECK (revision >= 1),
        created_at    INTEGER NOT NULL,
        updated_at    INTEGER NOT NULL,
        last_restored INTEGER,
        last_result   TEXT    CHECK (last_result IS NULL OR length(last_result) <= 20),
        json          TEXT    NOT NULL CHECK (length(json) <= 200000)
     );
     CREATE INDEX work_sessions_updated ON work_sessions(updated_at);
     CREATE TABLE work_session_revisions (
        session_id TEXT    NOT NULL REFERENCES work_sessions(id) ON DELETE CASCADE,
        number     INTEGER NOT NULL CHECK (number >= 1),
        created_at INTEGER NOT NULL,
        note       TEXT    NOT NULL CHECK (length(note) <= 200),
        changes    TEXT    NOT NULL CHECK (length(changes) <= 40000),
        json       TEXT    NOT NULL CHECK (length(json) <= 200000),
        PRIMARY KEY (session_id, number)
     );
     CREATE TABLE work_session_restores (
        id         TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'sr%'),
        session_id TEXT    NOT NULL CHECK (length(session_id) = 18),
        started_at INTEGER NOT NULL,
        state      TEXT    NOT NULL CHECK (length(state) <= 20),
        json       TEXT    NOT NULL CHECK (length(json) <= 60000)
     );
     CREATE TABLE work_session_settings (
        key   TEXT PRIMARY KEY CHECK (length(key) BETWEEN 1 AND 32),
        value TEXT NOT NULL CHECK (length(value) <= 4000)
     );",
    ),
    (
        15,
        // v15 (Phase 27): Note Studio. The note stays the Phase 08 `knowledge_notes` row; it gains a place, states, a
        // revision number and typed references. New tables: spaces, folders, bounded revisions, links bound to note
        // ids, templates, attachments (copied bytes live in `note_files`, so a note and its files are one
        // transaction and no path is ever built from a name). No existing note is moved or rewritten.
        "ALTER TABLE knowledge_notes ADD COLUMN space_id TEXT CHECK (space_id IS NULL OR length(space_id) = 18);
     ALTER TABLE knowledge_notes ADD COLUMN folder_id TEXT CHECK (folder_id IS NULL OR length(folder_id) = 18);
     ALTER TABLE knowledge_notes ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1));
     ALTER TABLE knowledge_notes ADD COLUMN archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1));
     ALTER TABLE knowledge_notes ADD COLUMN trashed_at INTEGER;
     ALTER TABLE knowledge_notes ADD COLUMN revision INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1);
     ALTER TABLE knowledge_notes ADD COLUMN daily TEXT CHECK (daily IS NULL OR length(daily) = 10);
     ALTER TABLE knowledge_notes ADD COLUMN template_id TEXT CHECK (template_id IS NULL OR length(template_id) <= 32);
     ALTER TABLE knowledge_notes ADD COLUMN sources TEXT NOT NULL DEFAULT '[]' CHECK (length(sources) <= 60000);
     CREATE INDEX knowledge_notes_updated ON knowledge_notes(trashed_at, updated_at);
     CREATE INDEX knowledge_notes_place ON knowledge_notes(space_id, folder_id);
     CREATE UNIQUE INDEX knowledge_notes_daily ON knowledge_notes(daily) WHERE daily IS NOT NULL AND trashed_at IS NULL;
     CREATE TABLE note_spaces (
        id         TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'ns%'),
        name       TEXT    NOT NULL CHECK (length(name) BETWEEN 1 AND 60),
        color      TEXT    NOT NULL CHECK (length(color) <= 16),
        icon       TEXT    NOT NULL CHECK (length(icon) <= 16),
        created_at INTEGER NOT NULL
     );
     CREATE TABLE note_folders (
        id        TEXT PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'nf%'),
        space_id  TEXT NOT NULL REFERENCES note_spaces(id) ON DELETE CASCADE,
        parent_id TEXT REFERENCES note_folders(id) ON DELETE CASCADE,
        name      TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 60),
        CHECK (parent_id IS NULL OR parent_id <> id)
     );
     CREATE TABLE note_revisions (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        note_id    INTEGER NOT NULL REFERENCES knowledge_notes(id) ON DELETE CASCADE,
        revision   INTEGER NOT NULL,
        created_at INTEGER NOT NULL,
        title      TEXT    NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
        body       TEXT    NOT NULL CHECK (length(body) <= 200000),
        reason     TEXT    NOT NULL CHECK (length(reason) <= 16),
        label      TEXT    NOT NULL CHECK (length(label) <= 80)
     );
     CREATE INDEX note_revisions_note ON note_revisions(note_id, id);
     CREATE TABLE note_links (
        note_id   INTEGER NOT NULL REFERENCES knowledge_notes(id) ON DELETE CASCADE,
        title_key TEXT    NOT NULL CHECK (length(title_key) <= 400),
        label     TEXT    NOT NULL CHECK (length(label) <= 200),
        target_id INTEGER REFERENCES knowledge_notes(id) ON DELETE SET NULL,
        ambiguous INTEGER NOT NULL CHECK (ambiguous IN (0, 1)),
        PRIMARY KEY (note_id, title_key)
     ) WITHOUT ROWID;
     CREATE INDEX note_links_target ON note_links(target_id);
     CREATE TABLE note_templates (
        id         TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'nt%'),
        name       TEXT    NOT NULL CHECK (length(name) BETWEEN 1 AND 60),
        body       TEXT    NOT NULL CHECK (length(body) <= 20000),
        base       TEXT    UNIQUE CHECK (base IS NULL OR length(base) <= 16),
        updated_at INTEGER NOT NULL
     );
     CREATE TABLE note_attachments (
        id         TEXT    PRIMARY KEY CHECK (length(id) = 18 AND id LIKE 'na%'),
        note_id    INTEGER NOT NULL REFERENCES knowledge_notes(id) ON DELETE CASCADE,
        name       TEXT    NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
        mime       TEXT    NOT NULL CHECK (length(mime) <= 80),
        size       INTEGER NOT NULL CHECK (size >= 0),
        sha256     TEXT    NOT NULL CHECK (length(sha256) <= 64),
        kind       TEXT    NOT NULL CHECK (kind IN ('copy', 'reference')),
        path       TEXT    CHECK (path IS NULL OR length(path) <= 1024),
        created_at INTEGER NOT NULL
     );
     CREATE INDEX note_attachments_note ON note_attachments(note_id);
     CREATE TABLE note_files (
        attachment_id TEXT PRIMARY KEY REFERENCES note_attachments(id) ON DELETE CASCADE,
        data          BLOB NOT NULL CHECK (length(data) <= 10485760)
     );
     CREATE TABLE note_settings (
        key   TEXT PRIMARY KEY CHECK (length(key) BETWEEN 1 AND 32),
        value TEXT NOT NULL CHECK (length(value) <= 4000)
     );",
    ),
];

pub const LATEST_VERSION: i64 = 15;
#[cfg(test)]
pub(crate) const MIGRATIONS_FOR_TEST: &[(i64, &str)] = MIGRATIONS;

pub(crate) fn migrate(
    conn: &Connection,
    path: &Path,
    existed: bool,
    app_version: &str,
) -> Result<OpenReport, PersistError> {
    run(conn, path, existed, app_version, MIGRATIONS)
}

/// Bring a staging database (S Backup) to exactly `version` with S's own steps. No file backup: it is S's own copy.
pub(crate) fn create_at(
    conn: &Connection,
    version: i64,
    app_version: &str,
) -> Result<(), PersistError> {
    let steps: &[(i64, &str)] = &MIGRATIONS[..version.clamp(0, LATEST_VERSION) as usize];
    run(conn, Path::new(":memory:"), false, app_version, steps).map(|_| ())
}

pub(crate) fn run(
    conn: &Connection,
    path: &Path,
    existed: bool,
    app_version: &str,
    steps: &[(i64, &str)],
) -> Result<OpenReport, PersistError> {
    let latest = steps.last().map(|s| s.0).unwrap_or(0);
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if current > latest {
        return Err(PersistError::NewerSchema {
            found: current,
            supported: latest,
        });
    }
    let mut backup = None;
    if existed && current > 0 && current < latest {
        let file = path.with_extension(format!("v{current}.bak"));
        if file.exists() {
            return Err(PersistError::Backup(format!(
                "{} already exists",
                file.display()
            )));
        }
        conn.execute("VACUUM INTO ?1", params![file.to_string_lossy()])
            .map_err(|e| PersistError::Backup(e.to_string()))?;
        backup = Some(file);
    }
    for (version, sql) in steps.iter().filter(|(v, _)| *v > current) {
        let step = || -> rusqlite::Result<()> {
            conn.execute_batch("BEGIN IMMEDIATE")?;
            conn.execute_batch(sql)?;
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at, app_version) VALUES (?1, ?2, ?3)",
                params![version, now_ms(), app_version],
            )?;
            conn.pragma_update(None, "user_version", version)?;
            conn.execute_batch("COMMIT")
        };
        if let Err(e) = step() {
            let _ = conn.execute_batch("ROLLBACK");
            return Err(PersistError::Migration {
                version: *version,
                msg: e.to_string(),
            });
        }
    }
    Ok(OpenReport {
        created: !existed || current == 0,
        from_version: current,
        to_version: latest,
        backup,
    })
}
