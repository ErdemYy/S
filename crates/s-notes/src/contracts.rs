//! Contracts for later phases. **Types only**: nothing here runs, schedules or turns a checkbox into a task.
//! Phase 28 (S Life) may ask the user to link one of these; S Note Studio never creates them by itself.
use serde::{Deserialize, Serialize};

/// A note another module refers to, by id; the title is looked up when it is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum NoteRef {
    Daily {
        note_id: i64,
        /// local day, `YYYY-MM-DD`
        day: String,
    },
    Journal {
        note_id: i64,
        day: String,
    },
    Study {
        note_id: i64,
    },
    Goal {
        note_id: i64,
        goal_id: String,
    },
    PersonalTask {
        note_id: i64,
    },
    /// a checklist item the user picked: the revision it was seen in and its position there
    Checklist {
        note_id: i64,
        revision: i64,
        line: u32,
    },
}
