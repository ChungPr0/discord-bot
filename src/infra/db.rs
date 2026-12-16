use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use tracing::{debug, info};

use crate::domain::{GuildSettings, SavedRoleOverwrite};

#[derive(Debug, Clone)]
pub struct TempChannelRecord {
    pub channel_id: u64,
    pub guild_id: u64,
    pub owner_id: u64,
    pub trigger_channel_id: Option<u64>,
    pub room_number: u32,
    pub panel_message_id: Option<u64>,
    pub is_locked: bool,
    pub is_hidden: bool,
    pub created_at: i64,
    pub base_overwrites: Vec<SavedRoleOverwrite>,
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(db_path: &str) -> Result<Self> {
        if let Some(parent) = Path::new(db_path).parent()
            && !parent.as_os_str().is_empty()
            && !parent.exists()
        {
            fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create database directory: {}", parent.display())
            })?;
            info!("Created database directory: {}", parent.display());
        }

        let conn = Connection::open(db_path)
            .with_context(|| format!("Failed to open SQLite at: {db_path}"))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA temp_store = MEMORY;
             PRAGMA cache_size = -4000;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
        .context("Failed to apply SQLite WAL pragmas")?;

        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_and_migrate()?;
        info!("SQLite WAL ready at: {db_path}");
        Ok(db)
    }

    fn init_and_migrate(&self) -> Result<()> {
        let conn = self.conn.lock().expect("Database mutex poisoned");

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS temporary_channels (
                channel_id INTEGER PRIMARY KEY,
                owner_id INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS guild_settings (
                guild_id INTEGER PRIMARY KEY,
                data_json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS bot_metadata (
                key TEXT PRIMARY KEY,
                value TEXT
            );",
        )
        .context("Failed to initialize SQLite tables")?;

        let mut existing_cols = HashSet::new();
        {
            let mut stmt = conn.prepare("PRAGMA table_info(temporary_channels)")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
            for col in rows.flatten() {
                existing_cols.insert(col);
            }
        }

        let migrations = [
            (
                "guild_id",
                "ALTER TABLE temporary_channels ADD COLUMN guild_id INTEGER NOT NULL DEFAULT 0",
            ),
            (
                "panel_message_id",
                "ALTER TABLE temporary_channels ADD COLUMN panel_message_id INTEGER",
            ),
            (
                "is_locked",
                "ALTER TABLE temporary_channels ADD COLUMN is_locked INTEGER NOT NULL DEFAULT 0",
            ),
            (
                "is_hidden",
                "ALTER TABLE temporary_channels ADD COLUMN is_hidden INTEGER NOT NULL DEFAULT 0",
            ),
            (
                "created_at",
                "ALTER TABLE temporary_channels ADD COLUMN created_at INTEGER NOT NULL DEFAULT 0",
            ),
            (
                "base_overwrites_json",
                "ALTER TABLE temporary_channels ADD COLUMN base_overwrites_json TEXT NOT NULL DEFAULT '[]'",
            ),
            (
                "trigger_channel_id",
                "ALTER TABLE temporary_channels ADD COLUMN trigger_channel_id INTEGER",
            ),
            (
                "room_number",
                "ALTER TABLE temporary_channels ADD COLUMN room_number INTEGER NOT NULL DEFAULT 0",
            ),
        ];

        for (col_name, alter_sql) in migrations {
            if !existing_cols.contains(col_name) {
                conn.execute(alter_sql, [])
                    .with_context(|| format!("Failed migrating column {col_name}"))?;
                info!("Migrated temporary_channels: added column {col_name}");
            }
        }

        Ok(())
    }

    pub fn save_guild_settings(&self, settings: &GuildSettings) -> Result<()> {
        let json = serde_json::to_string(settings).context("Failed to serialize GuildSettings")?;
        let now = chrono::Utc::now().timestamp();
        let conn = self.conn.lock().expect("Database mutex poisoned");
        conn.execute(
            "INSERT INTO guild_settings (guild_id, data_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(guild_id) DO UPDATE SET
                data_json = excluded.data_json,
                updated_at = excluded.updated_at",
            params![settings.guild_id as i64, json, now],
        )?;
        debug!("Saved guild settings for {}", settings.guild_id);
        Ok(())
    }

    pub fn load_all_guild_settings(&self) -> Result<Vec<GuildSettings>> {
        let conn = self.conn.lock().expect("Database mutex poisoned");
        let mut stmt = conn.prepare("SELECT guild_id, data_json FROM guild_settings")?;
        let rows = stmt.query_map([], |row| {
            let gid: i64 = row.get(0)?;
            let raw_json: String = row.get(1)?;
            Ok((gid as u64, raw_json))
        })?;

        let mut list = Vec::new();
        for item in rows {
            let (gid, raw_json) = item?;
            let mut parsed: GuildSettings = serde_json::from_str(&raw_json).unwrap_or_default();
            parsed.guild_id = gid;
            list.push(parsed);
        }
        Ok(list)
    }

    pub fn save_metadata(&self, key: &str, value: Option<&str>) -> Result<()> {
        let conn = self.conn.lock().expect("Database mutex poisoned");
        conn.execute(
            "INSERT OR REPLACE INTO bot_metadata (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_metadata(&self, key: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().expect("Database mutex poisoned");
        let mut stmt = conn.prepare("SELECT value FROM bot_metadata WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            Ok(row.get(0)?)
        } else {
            Ok(None)
        }
    }

    pub fn upsert_temp_channel(&self, record: &TempChannelRecord) -> Result<()> {
        let base_json =
            serde_json::to_string(&record.base_overwrites).unwrap_or_else(|_| "[]".to_string());
        let conn = self.conn.lock().expect("Database mutex poisoned");
        conn.execute(
            "INSERT INTO temporary_channels (
                channel_id, guild_id, owner_id, trigger_channel_id, room_number, panel_message_id, is_locked, is_hidden, created_at, base_overwrites_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(channel_id) DO UPDATE SET
                guild_id = CASE WHEN excluded.guild_id > 0 THEN excluded.guild_id ELSE temporary_channels.guild_id END,
                owner_id = excluded.owner_id,
                trigger_channel_id = COALESCE(excluded.trigger_channel_id, temporary_channels.trigger_channel_id),
                room_number = CASE
                    WHEN excluded.room_number > 0 THEN excluded.room_number
                    ELSE temporary_channels.room_number
                END,
                panel_message_id = COALESCE(excluded.panel_message_id, temporary_channels.panel_message_id),
                is_locked = excluded.is_locked,
                is_hidden = excluded.is_hidden,
                created_at = CASE
                    WHEN temporary_channels.created_at > 0 THEN temporary_channels.created_at
                    ELSE excluded.created_at
                END,
                base_overwrites_json = CASE
                    WHEN excluded.base_overwrites_json != '[]' THEN excluded.base_overwrites_json
                    ELSE temporary_channels.base_overwrites_json
                END",
            params![
                record.channel_id as i64,
                record.guild_id as i64,
                record.owner_id as i64,
                record.trigger_channel_id.map(|id| id as i64),
                record.room_number as i64,
                record.panel_message_id.map(|id| id as i64),
                i32::from(record.is_locked),
                i32::from(record.is_hidden),
                record.created_at,
                base_json,
            ],
        )?;
        Ok(())
    }

    pub fn delete_temp_channel(&self, channel_id: u64) -> Result<()> {
        let conn = self.conn.lock().expect("Database mutex poisoned");
        conn.execute(
            "DELETE FROM temporary_channels WHERE channel_id = ?1",
            params![channel_id as i64],
        )?;
        Ok(())
    }

    pub fn get_all_temp_channels(&self) -> Result<Vec<TempChannelRecord>> {
        let conn = self.conn.lock().expect("Database mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT channel_id, guild_id, owner_id, trigger_channel_id, room_number, panel_message_id, is_locked, is_hidden, created_at, base_overwrites_json
             FROM temporary_channels",
        )?;

        let rows = stmt.query_map([], |row| {
            let channel_id: i64 = row.get(0)?;
            let guild_id: i64 = row.get::<_, Option<i64>>(1)?.unwrap_or(0);
            let owner_id: i64 = row.get(2)?;
            let trigger_channel_id: Option<i64> = row.get(3)?;
            let room_number: i64 = row.get::<_, Option<i64>>(4)?.unwrap_or(0);
            let panel_message_id: Option<i64> = row.get(5)?;
            let is_locked: i32 = row.get::<_, Option<i32>>(6)?.unwrap_or(0);
            let is_hidden: i32 = row.get::<_, Option<i32>>(7)?.unwrap_or(0);
            let created_at: i64 = row.get::<_, Option<i64>>(8)?.unwrap_or(0);
            let base_json: String = row
                .get::<_, Option<String>>(9)?
                .unwrap_or_else(|| "[]".to_string());
            let base_overwrites: Vec<SavedRoleOverwrite> =
                serde_json::from_str(&base_json).unwrap_or_default();

            Ok(TempChannelRecord {
                channel_id: channel_id as u64,
                guild_id: guild_id as u64,
                owner_id: owner_id as u64,
                trigger_channel_id: trigger_channel_id.map(|id| id as u64),
                room_number: room_number.max(0) as u32,
                panel_message_id: panel_message_id.map(|id| id as u64),
                is_locked: is_locked != 0,
                is_hidden: is_hidden != 0,
                created_at,
                base_overwrites,
            })
        })?;

        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }

    pub fn checkpoint(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db_file(tag: &str) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("community_bot_refactor_{tag}_{nanos}.db"))
            .to_string_lossy()
            .to_string()
    }

    #[test]
    fn persists_guild_settings_and_role_overwrites_snapshot() {
        let path = temp_db_file("settings");
        {
            let raw = Connection::open(&path).unwrap();
            raw.execute_batch(
                "CREATE TABLE temporary_channels (
                    channel_id INTEGER PRIMARY KEY,
                    owner_id INTEGER
                );
                INSERT INTO temporary_channels (channel_id, owner_id)
                VALUES (123456789, 987654321);",
            )
            .unwrap();
        }

        let db = Database::open(&path).unwrap();
        let channels = db.get_all_temp_channels().unwrap();
        assert_eq!(channels.len(), 1);
        assert!(channels[0].base_overwrites.is_empty());

        db.upsert_temp_channel(&TempChannelRecord {
            channel_id: 123456789,
            guild_id: 555,
            owner_id: 987654321,
            trigger_channel_id: Some(333),
            room_number: 2,
            panel_message_id: Some(777),
            is_locked: true,
            is_hidden: false,
            created_at: 1_700_000_000,
            base_overwrites: vec![SavedRoleOverwrite {
                role_id: 555,
                allow_bits: 1024,
                deny_bits: 0,
            }],
        })
        .unwrap();

        let reloaded_ch = db.get_all_temp_channels().unwrap();
        assert_eq!(reloaded_ch[0].trigger_channel_id, Some(333));
        assert_eq!(reloaded_ch[0].room_number, 2);
        assert_eq!(reloaded_ch[0].base_overwrites.len(), 1);
        assert_eq!(reloaded_ch[0].base_overwrites[0].allow_bits, 1024);

        let mut gs = GuildSettings {
            guild_id: 555666777,
            welcome_channel_id: Some(111222333),
            ..Default::default()
        };
        gs.emojis
            .set("verify".to_string(), "<:verified:999888777>".to_string());
        gs.emojis.set("star".to_string(), "⭐".to_string());
        db.save_guild_settings(&gs).unwrap();

        let loaded = db.load_all_guild_settings().unwrap();
        assert_eq!(loaded.len(), 1);
        assert!(!loaded[0].welcome_dm_enabled);
        assert_eq!(loaded[0].emojis.get("verify"), "<:verified:999888777>");
        assert_eq!(loaded[0].emojis.get("star"), "⭐");

        drop(db);
        let _ = fs::remove_file(&path);
    }
}
