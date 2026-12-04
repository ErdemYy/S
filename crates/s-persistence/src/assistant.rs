//! S Assistant records (schema v10, Phase 11). Storage only: what may be stored (no credentials, no raw tool
//! payloads), text bounds and retention rules live in `s-assistant`, which validates every row it reads back.
use crate::{Db, PersistError};
use rusqlite::{OptionalExtension, params};

/// Hard caps on top of the user's retention days.
pub const CONVERSATIONS_MAX: i64 = 500;
pub const MESSAGES_PER_CONVERSATION_MAX: i64 = 400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationRow {
    pub id: String,
    pub title: String,
    pub provider: String,
    pub project_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageRow {
    pub seq: i64,
    pub role: String,
    pub text: String,
    pub meta: String,
    pub at: i64,
}

impl Db {
    pub fn asst_conv_upsert(&self, r: &ConversationRow) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO assistant_conversations (id, title, provider, project_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET title = excluded.title, provider = excluded.provider,
               project_id = excluded.project_id, updated_at = excluded.updated_at",
            params![r.id, r.title, r.provider, r.project_id, r.created_at, r.updated_at],
        )?;
        Ok(())
    }
    pub fn asst_conv_list(&self, limit: i64) -> Result<Vec<ConversationRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, title, provider, project_id, created_at, updated_at FROM assistant_conversations
             ORDER BY updated_at DESC LIMIT ?1",
        )?;
        let rows = st
            .query_map(params![limit.clamp(1, CONVERSATIONS_MAX)], |r| {
                Ok(ConversationRow {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    provider: r.get(2)?,
                    project_id: r.get(3)?,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn asst_conv_get(&self, id: &str) -> Result<Option<ConversationRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT id, title, provider, project_id, created_at, updated_at FROM assistant_conversations WHERE id = ?1",
                params![id],
                |r| {
                    Ok(ConversationRow {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        provider: r.get(2)?,
                        project_id: r.get(3)?,
                        created_at: r.get(4)?,
                        updated_at: r.get(5)?,
                    })
                },
            )
            .optional()?)
    }
    /// Append one message (next sequence number); trims the oldest messages above the per-conversation cap.
    pub fn asst_msg_append(
        &self,
        conv: &str,
        role: &str,
        text: &str,
        meta: &str,
        at: i64,
    ) -> Result<i64, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let seq: i64 = tx.query_row(
            "SELECT COALESCE(MAX(seq) + 1, 0) FROM assistant_messages WHERE conversation_id = ?1",
            params![conv],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO assistant_messages (conversation_id, seq, role, text, meta, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![conv, seq, role, text, meta, at],
        )?;
        tx.execute(
            "DELETE FROM assistant_messages WHERE conversation_id = ?1 AND seq <= ?2",
            params![conv, seq - MESSAGES_PER_CONVERSATION_MAX],
        )?;
        tx.execute(
            "UPDATE assistant_conversations SET updated_at = MAX(updated_at, ?2) WHERE id = ?1",
            params![conv, at],
        )?;
        tx.commit()?;
        Ok(seq)
    }
    pub fn asst_msg_update_meta(
        &self,
        conv: &str,
        seq: i64,
        meta: &str,
    ) -> Result<(), PersistError> {
        self.c().execute(
            "UPDATE assistant_messages SET meta = ?3 WHERE conversation_id = ?1 AND seq = ?2",
            params![conv, seq, meta],
        )?;
        Ok(())
    }
    pub fn asst_msg_list(&self, conv: &str) -> Result<Vec<MessageRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT seq, role, text, meta, at FROM assistant_messages WHERE conversation_id = ?1 ORDER BY seq LIMIT ?2",
        )?;
        let rows = st
            .query_map(params![conv, MESSAGES_PER_CONVERSATION_MAX], |r| {
                Ok(MessageRow {
                    seq: r.get(0)?,
                    role: r.get(1)?,
                    text: r.get(2)?,
                    meta: r.get(3)?,
                    at: r.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    /// Delete one conversation and its messages. Returns whether it existed.
    pub fn asst_conv_delete(&self, id: &str) -> Result<bool, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        tx.execute(
            "DELETE FROM assistant_messages WHERE conversation_id = ?1",
            params![id],
        )?;
        let n = tx.execute(
            "DELETE FROM assistant_conversations WHERE id = ?1",
            params![id],
        )?;
        tx.commit()?;
        Ok(n > 0)
    }
    /// Delete every conversation (and message). Returns the number of conversations removed.
    pub fn asst_clear(&self) -> Result<i64, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM assistant_messages", [])?;
        let n = tx.execute("DELETE FROM assistant_conversations", [])?;
        tx.commit()?;
        Ok(n as i64)
    }
    /// Retention: conversations not updated since `before` (and anything above the cap) are removed.
    pub fn asst_prune(&self, before: i64) -> Result<i64, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let n = tx.execute(
            "DELETE FROM assistant_conversations WHERE updated_at < ?1
               OR id NOT IN (SELECT id FROM assistant_conversations ORDER BY updated_at DESC LIMIT ?2)",
            params![before, CONVERSATIONS_MAX],
        )?;
        tx.execute(
            "DELETE FROM assistant_messages WHERE conversation_id NOT IN (SELECT id FROM assistant_conversations)",
            [],
        )?;
        tx.commit()?;
        Ok(n as i64)
    }
    pub fn asst_counts(&self) -> Result<(i64, i64), PersistError> {
        let c = self.c();
        let a = c.query_row("SELECT COUNT(*) FROM assistant_conversations", [], |r| {
            r.get(0)
        })?;
        let b = c.query_row("SELECT COUNT(*) FROM assistant_messages", [], |r| r.get(0))?;
        Ok((a, b))
    }
    pub fn asst_setting_get(&self, key: &str) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT value FROM assistant_settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn asst_setting_set(&self, key: &str, value: &str) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO assistant_settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}
