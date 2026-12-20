mod interactions;
mod lifecycle;
mod panel;
mod permissions;

pub use panel::{JtcPanelView, render_jtc_panel_v2};

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dashmap::{DashMap, DashSet};
use serenity::all::{ChannelId, Context, GuildId, MessageId, PermissionOverwrite, UserId};
use tokio::sync::{Mutex as AsyncMutex, mpsc};
use tracing::{error, info};

use crate::domain::SavedRoleOverwrite;
use crate::infra::{Database, SettingsStore, TempChannelRecord, telemetry};

const RENAME_WINDOW: Duration = Duration::from_secs(600);
const RENAME_MAX_PER_WINDOW: usize = 2;

enum RoomDbOp {
    Upsert(TempChannelRecord),
    Delete(u64),
}

#[derive(Debug, Clone)]
pub struct RoomState {
    pub guild_id: GuildId,
    pub owner_id: UserId,
    pub trigger_channel_id: Option<ChannelId>,
    pub room_number: u32,
    pub panel_message_id: Option<MessageId>,
    pub is_locked: bool,
    pub is_hidden: bool,
    pub user_limit: u32,
    pub created_at: i64,
    pub base_overwrites: Vec<SavedRoleOverwrite>,
    pub cached_overwrites: Vec<PermissionOverwrite>,
}

pub(super) struct CreatingGuard {
    pub set: Arc<DashSet<UserId>>,
    pub user_id: UserId,
}

impl Drop for CreatingGuard {
    fn drop(&mut self) {
        self.set.remove(&self.user_id);
    }
}

pub struct JoinToCreateService {
    pub(super) settings: Arc<SettingsStore>,
    pub(super) db: Arc<Database>,
    db_tx: Option<mpsc::UnboundedSender<RoomDbOp>>,
    db_worker: Mutex<Option<JoinHandle<()>>>,
    pub(super) rooms: DashMap<ChannelId, RoomState>,
    pub(super) room_locks: DashMap<ChannelId, Arc<AsyncMutex<()>>>,
    pub(super) creating_users: Arc<DashSet<UserId>>,
    pub(super) rename_history: DashMap<ChannelId, Vec<Instant>>,
    pub(super) cleaned_guilds: DashSet<GuildId>,
}

impl Drop for JoinToCreateService {
    fn drop(&mut self) {
        self.db_tx.take();
        if let Ok(mut guard) = self.db_worker.lock()
            && let Some(handle) = guard.take()
        {
            let _ = handle.join();
        }
    }
}

impl JoinToCreateService {
    pub fn new(settings: Arc<SettingsStore>, db: Arc<Database>) -> Self {
        let rooms = DashMap::new();
        match db.get_all_temp_channels() {
            Ok(records) => {
                let count = records.len();
                for rec in records {
                    let created_at = if rec.created_at > 0 {
                        rec.created_at
                    } else {
                        telemetry::now_unix()
                    };
                    rooms.insert(
                        ChannelId::new(rec.channel_id),
                        RoomState {
                            guild_id: GuildId::new(rec.guild_id),
                            owner_id: UserId::new(rec.owner_id),
                            trigger_channel_id: rec.trigger_channel_id.map(ChannelId::new),
                            room_number: rec.room_number,
                            panel_message_id: rec.panel_message_id.map(MessageId::new),
                            is_locked: rec.is_locked,
                            is_hidden: rec.is_hidden,
                            user_limit: 0,
                            created_at,
                            base_overwrites: rec.base_overwrites,
                            cached_overwrites: Vec::new(),
                        },
                    );
                }
                info!("[JTC] Restored {count} temporary voice room(s) from SQLite");
            }
            Err(err) => {
                error!("[JTC] Failed restoring temporary rooms from SQLite: {err:#}");
            }
        }

        let (db_tx, mut db_rx) = mpsc::unbounded_channel::<RoomDbOp>();
        let db_worker = Arc::clone(&db);
        let worker_handle = match std::thread::Builder::new()
            .name("jtc-db-writer".to_string())
            .spawn(move || {
                while let Some(op) = db_rx.blocking_recv() {
                    match op {
                        RoomDbOp::Upsert(rec) => {
                            let cid = rec.channel_id;
                            if let Err(err) = db_worker.upsert_temp_channel(&rec) {
                                error!("[JTC] Failed persisting room {cid}: {err:#}");
                            }
                        }
                        RoomDbOp::Delete(cid) => {
                            if let Err(err) = db_worker.delete_temp_channel(cid) {
                                error!("[JTC] Failed removing room {cid} from SQLite: {err:#}");
                            }
                        }
                    }
                }
            }) {
            Ok(handle) => Some(handle),
            Err(err) => {
                error!("[JTC] Failed spawning background SQLite writer thread: {err}");
                None
            }
        };

        Self {
            settings,
            db,
            db_tx: worker_handle.as_ref().map(|_| db_tx),
            db_worker: Mutex::new(worker_handle),
            rooms,
            room_locks: DashMap::new(),
            creating_users: Arc::new(DashSet::new()),
            rename_history: DashMap::new(),
            cleaned_guilds: DashSet::new(),
        }
    }

    pub fn room_lock(&self, channel_id: ChannelId) -> Arc<AsyncMutex<()>> {
        Arc::clone(
            self.room_locks
                .entry(channel_id)
                .or_insert_with(|| Arc::new(AsyncMutex::new(())))
                .value(),
        )
    }

    pub fn active_room_count(&self) -> usize {
        self.rooms.len()
    }

    pub fn active_room_count_for_guild(&self, guild_id: GuildId) -> usize {
        self.rooms
            .iter()
            .filter(|r| r.value().guild_id == guild_id)
            .count()
    }

    pub fn active_room_count_for_hub(
        &self,
        guild_id: GuildId,
        trigger_channel_id: ChannelId,
    ) -> usize {
        self.rooms
            .iter()
            .filter(|r| {
                r.value().guild_id == guild_id
                    && r.value().trigger_channel_id == Some(trigger_channel_id)
            })
            .count()
    }

    pub fn is_temp_room(&self, channel_id: ChannelId) -> bool {
        self.rooms.contains_key(&channel_id)
    }

    pub(super) fn next_room_number(&self, guild_id: GuildId, trigger_channel_id: ChannelId) -> u32 {
        let used: HashSet<u32> = self
            .rooms
            .iter()
            .filter(|r| {
                r.value().guild_id == guild_id
                    && r.value().trigger_channel_id == Some(trigger_channel_id)
                    && r.value().room_number > 0
            })
            .map(|r| r.value().room_number)
            .collect();

        (1..).find(|n| !used.contains(n)).unwrap_or(1)
    }

    pub fn get_room(&self, channel_id: ChannelId) -> Option<RoomState> {
        self.rooms.get(&channel_id).map(|r| r.clone())
    }

    pub fn update_room_state<F>(&self, channel_id: ChannelId, mutator: F) -> Option<RoomState>
    where
        F: FnOnce(&mut RoomState),
    {
        let mut entry = self.rooms.get_mut(&channel_id)?;
        mutator(&mut entry);
        let cloned = entry.clone();
        drop(entry);
        self.persist_room(channel_id, &cloned);
        Some(cloned)
    }

    pub fn check_and_record_rename(&self, channel_id: ChannelId) -> Result<(), i64> {
        let now = Instant::now();
        let mut entry = self.rename_history.entry(channel_id).or_default();
        entry.retain(|t| now.duration_since(*t) < RENAME_WINDOW);

        if entry.len() >= RENAME_MAX_PER_WINDOW {
            let oldest = entry[0];
            let wait_left = RENAME_WINDOW.saturating_sub(now.duration_since(oldest));
            let unlock_unix = telemetry::now_unix() + wait_left.as_secs() as i64 + 1;
            return Err(unlock_unix);
        }

        entry.push(now);
        Ok(())
    }

    pub fn human_members_in_channel(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
    ) -> Vec<UserId> {
        let Some(guild) = ctx.cache.guild(guild_id) else {
            return Vec::new();
        };

        guild
            .voice_states
            .values()
            .filter(|vs| vs.channel_id == Some(channel_id))
            .filter(|vs| {
                guild
                    .members
                    .get(&vs.user_id)
                    .map(|m| !m.user.bot)
                    .unwrap_or(true)
            })
            .map(|vs| vs.user_id)
            .collect()
    }

    pub fn find_member_voice_channel(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        user_id: UserId,
    ) -> Option<ChannelId> {
        let guild = ctx.cache.guild(guild_id)?;
        guild
            .voice_states
            .get(&user_id)
            .and_then(|vs| vs.channel_id)
    }

    pub(super) fn persist_room(&self, channel_id: ChannelId, state: &RoomState) {
        let rec = TempChannelRecord {
            channel_id: channel_id.get(),
            guild_id: state.guild_id.get(),
            owner_id: state.owner_id.get(),
            trigger_channel_id: state.trigger_channel_id.map(ChannelId::get),
            room_number: state.room_number,
            panel_message_id: state.panel_message_id.map(MessageId::get),
            is_locked: state.is_locked,
            is_hidden: state.is_hidden,
            created_at: state.created_at,
            base_overwrites: state.base_overwrites.clone(),
        };
        if let Some(ref tx) = self.db_tx {
            if let Err(err) = tx.send(RoomDbOp::Upsert(rec)) {
                let RoomDbOp::Upsert(rec) = err.0 else {
                    return;
                };
                if let Err(db_err) = self.db.upsert_temp_channel(&rec) {
                    error!("[JTC] Failed persisting room {channel_id}: {db_err:#}");
                }
            }
        } else if let Err(db_err) = self.db.upsert_temp_channel(&rec) {
            error!("[JTC] Failed persisting room {channel_id}: {db_err:#}");
        }
    }

    pub(super) fn forget_room(&self, channel_id: ChannelId) {
        self.rooms.remove(&channel_id);
        self.room_locks.remove(&channel_id);
        self.rename_history.remove(&channel_id);
        let queued = self
            .db_tx
            .as_ref()
            .is_some_and(|tx| tx.send(RoomDbOp::Delete(channel_id.get())).is_ok());
        if !queued && let Err(err) = self.db.delete_temp_channel(channel_id.get()) {
            error!("[JTC] Failed removing room {channel_id} from SQLite: {err:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn async_room_db_writer_preserves_fifo_order_and_flushes_on_drop() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir()
            .join(format!("jtc_fifo_test_{nanos}.db"))
            .to_string_lossy()
            .to_string();

        let db = Arc::new(Database::open(&path).unwrap());
        let settings = Arc::new(SettingsStore::load(Arc::clone(&db)).unwrap());

        {
            let svc = JoinToCreateService::new(settings, Arc::clone(&db));
            let ch_keep = ChannelId::new(1001);
            let ch_drop = ChannelId::new(1002);

            let base_state = RoomState {
                guild_id: GuildId::new(999),
                owner_id: UserId::new(42),
                trigger_channel_id: Some(ChannelId::new(500)),
                room_number: 1,
                panel_message_id: Some(MessageId::new(77)),
                is_locked: false,
                is_hidden: false,
                user_limit: 0,
                created_at: 1_700_000_000,
                base_overwrites: Vec::new(),
                cached_overwrites: Vec::new(),
            };

            let mut locked_state = base_state.clone();
            locked_state.is_locked = true;

            svc.persist_room(ch_keep, &base_state);
            svc.persist_room(ch_keep, &locked_state);
            svc.persist_room(ch_drop, &base_state);
            svc.forget_room(ch_drop);

            // Verify next_room_number allocates smallest available integer per hub
            let guild = GuildId::new(999);
            let hub_a = ChannelId::new(500);
            let hub_b = ChannelId::new(600);
            assert_eq!(svc.next_room_number(guild, hub_a), 1);

            svc.rooms.insert(
                ChannelId::new(2001),
                RoomState {
                    room_number: 1,
                    ..base_state.clone()
                },
            );
            svc.rooms.insert(
                ChannelId::new(2003),
                RoomState {
                    room_number: 3,
                    ..base_state.clone()
                },
            );
            assert_eq!(svc.next_room_number(guild, hub_a), 2);
            assert_eq!(svc.next_room_number(guild, hub_b), 1);
        } // Drop flushes all queued ops in strict FIFO order.

        let rows = db.get_all_temp_channels().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].channel_id, 1001);
        assert_eq!(rows[0].trigger_channel_id, Some(500));
        assert_eq!(rows[0].room_number, 1);
        assert!(rows[0].is_locked);

        drop(db);
        let _ = std::fs::remove_file(&path);
    }
}
