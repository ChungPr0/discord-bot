mod interactions;
mod lifecycle;
mod panel;
mod permissions;

use std::sync::Arc;
use std::time::{Duration, Instant};

use dashmap::{DashMap, DashSet};
use serenity::all::{ChannelId, Context, GuildId, MessageId, UserId};
use tokio::sync::Mutex as AsyncMutex;
use tracing::{error, info};

use crate::domain::SavedRoleOverwrite;
use crate::infra::{Database, SettingsStore, TempChannelRecord, telemetry};

const RENAME_WINDOW: Duration = Duration::from_secs(600);
const RENAME_MAX_PER_WINDOW: usize = 2;

#[derive(Debug, Clone)]
pub struct RoomState {
    pub guild_id: GuildId,
    pub owner_id: UserId,
    pub panel_message_id: Option<MessageId>,
    pub is_locked: bool,
    pub is_hidden: bool,
    pub user_limit: u32,
    pub created_at: i64,
    pub base_overwrites: Vec<SavedRoleOverwrite>,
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
    pub(super) rooms: DashMap<ChannelId, RoomState>,
    pub(super) room_locks: DashMap<ChannelId, Arc<AsyncMutex<()>>>,
    pub(super) creating_users: Arc<DashSet<UserId>>,
    pub(super) rename_history: DashMap<ChannelId, Vec<Instant>>,
    pub(super) cleaned_guilds: DashSet<GuildId>,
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
                            panel_message_id: rec.panel_message_id.map(MessageId::new),
                            is_locked: rec.is_locked,
                            is_hidden: rec.is_hidden,
                            user_limit: 0,
                            created_at,
                            base_overwrites: rec.base_overwrites,
                        },
                    );
                }
                info!("[JTC] Restored {count} temporary voice room(s) from SQLite");
            }
            Err(err) => {
                error!("[JTC] Failed restoring temporary rooms from SQLite: {err:#}");
            }
        }

        Self {
            settings,
            db,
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
            panel_message_id: state.panel_message_id.map(MessageId::get),
            is_locked: state.is_locked,
            is_hidden: state.is_hidden,
            created_at: state.created_at,
            base_overwrites: state.base_overwrites.clone(),
        };
        if let Err(err) = self.db.upsert_temp_channel(&rec) {
            error!("[JTC] Failed persisting room {channel_id}: {err:#}");
        }
    }

    pub(super) fn forget_room(&self, channel_id: ChannelId) {
        self.rooms.remove(&channel_id);
        self.room_locks.remove(&channel_id);
        self.rename_history.remove(&channel_id);
        if let Err(err) = self.db.delete_temp_channel(channel_id.get()) {
            error!("[JTC] Failed removing room {channel_id} from SQLite: {err:#}");
        }
    }
}
