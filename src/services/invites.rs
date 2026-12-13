use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dashmap::DashMap;
use serenity::all::{Context, GuildId, InviteCreateEvent, InviteDeleteEvent, User};
use tokio::sync::Mutex as AsyncMutex;
use tracing::{debug, info, warn};

const RECENT_DELETE_TTL: Duration = Duration::from_secs(15);

#[derive(Debug, Clone)]
pub struct CachedInvite {
    pub code: String,
    pub inviter_id: Option<u64>,
    pub inviter_name: String,
    pub uses: u64,
    pub max_uses: u64,
}

#[derive(Debug, Clone)]
pub struct ResolvedJoinInvite {
    pub inviter_mention: String,
    pub inviter_name: String,
    pub code: String,
    pub uses: u64,
}

impl Default for ResolvedJoinInvite {
    fn default() -> Self {
        Self {
            inviter_mention: "Unknown".to_string(),
            inviter_name: "Unknown".to_string(),
            code: "unknown".to_string(),
            uses: 0,
        }
    }
}

pub struct InviteTracker {
    guilds: DashMap<GuildId, HashMap<String, CachedInvite>>,
    recently_deleted: DashMap<(GuildId, String), (CachedInvite, Instant)>,
    join_locks: DashMap<GuildId, Arc<AsyncMutex<()>>>,
}

impl Default for InviteTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl InviteTracker {
    pub fn new() -> Self {
        Self {
            guilds: DashMap::new(),
            recently_deleted: DashMap::new(),
            join_locks: DashMap::new(),
        }
    }

    fn guild_lock(&self, guild_id: GuildId) -> Arc<AsyncMutex<()>> {
        Arc::clone(
            self.join_locks
                .entry(guild_id)
                .or_insert_with(|| Arc::new(AsyncMutex::new(())))
                .value(),
        )
    }

    fn extract_inviter(inviter: Option<&User>) -> (Option<u64>, String) {
        match inviter {
            Some(u) => {
                let name = u.global_name.clone().unwrap_or_else(|| u.name.clone());
                (Some(u.id.get()), name)
            }
            None => (None, "Unknown".to_string()),
        }
    }

    pub async fn sync_guild(&self, ctx: &Context, guild_id: GuildId) {
        match guild_id.invites(&ctx.http).await {
            Ok(invites) => {
                let mut map = HashMap::with_capacity(invites.len());
                for inv in invites {
                    let (inviter_id, inviter_name) = Self::extract_inviter(inv.inviter.as_ref());
                    map.insert(
                        inv.code.clone(),
                        CachedInvite {
                            code: inv.code,
                            inviter_id,
                            inviter_name,
                            uses: inv.uses,
                            max_uses: u64::from(inv.max_uses),
                        },
                    );
                }
                let count = map.len();
                self.guilds.insert(guild_id, map);
                info!("[Invites] Cached {count} invite(s) for guild {guild_id}");
            }
            Err(err) => {
                warn!(
                    "[Invites] Could not fetch invites for guild {guild_id} (grant Manage Server to enable invite tracking): {err}"
                );
            }
        }
    }

    pub fn handle_invite_create(&self, event: &InviteCreateEvent) {
        let Some(guild_id) = event.guild_id else {
            return;
        };
        let (inviter_id, inviter_name) = Self::extract_inviter(event.inviter.as_ref());
        let entry = CachedInvite {
            code: event.code.clone(),
            inviter_id,
            inviter_name,
            uses: event.uses,
            max_uses: u64::from(event.max_uses),
        };
        self.guilds
            .entry(guild_id)
            .or_default()
            .insert(event.code.clone(), entry);
        debug!(
            "[Invites] Added invite '{}' in guild {guild_id}",
            event.code
        );
    }

    pub fn handle_invite_delete(&self, event: &InviteDeleteEvent) {
        let Some(guild_id) = event.guild_id else {
            return;
        };
        let removed = self
            .guilds
            .get_mut(&guild_id)
            .and_then(|mut map| map.remove(&event.code));

        if let Some(cached) = removed
            && cached.max_uses > 0
            && cached.uses + 1 >= cached.max_uses
        {
            self.prune_expired_deleted();
            self.recently_deleted
                .insert((guild_id, event.code.clone()), (cached, Instant::now()));
        }
    }

    fn prune_expired_deleted(&self) {
        let now = Instant::now();
        self.recently_deleted
            .retain(|_, (_, ts)| now.duration_since(*ts) <= RECENT_DELETE_TTL);
    }

    pub async fn resolve_member_join(
        &self,
        ctx: &Context,
        guild_id: GuildId,
    ) -> ResolvedJoinInvite {
        let lock = self.guild_lock(guild_id);
        let _guard = lock.lock().await;
        self.prune_expired_deleted();

        let Ok(live_invites) = guild_id.invites(&ctx.http).await else {
            return ResolvedJoinInvite::default();
        };

        let mut new_map = HashMap::with_capacity(live_invites.len());
        let mut matched: Option<CachedInvite> = None;

        {
            let old_map = self.guilds.get(&guild_id);
            for inv in live_invites {
                let (inviter_id, inviter_name) = Self::extract_inviter(inv.inviter.as_ref());
                let current = CachedInvite {
                    code: inv.code.clone(),
                    inviter_id,
                    inviter_name,
                    uses: inv.uses,
                    max_uses: u64::from(inv.max_uses),
                };

                if matched.is_none()
                    && let Some(ref old) = old_map
                {
                    if let Some(prev) = old.get(&inv.code) {
                        if inv.uses > prev.uses {
                            matched = Some(current.clone());
                        }
                    } else if inv.uses > 0 {
                        matched = Some(current.clone());
                    }
                }

                new_map.insert(inv.code, current);
            }
        }

        if matched.is_none() {
            let mut candidate_key: Option<(GuildId, String)> = None;
            for item in self.recently_deleted.iter() {
                if item.key().0 == guild_id && !new_map.contains_key(&item.key().1) {
                    candidate_key = Some(item.key().clone());
                    break;
                }
            }
            if let Some(key) = candidate_key
                && let Some((_, (mut cached, _))) = self.recently_deleted.remove(&key)
            {
                cached.uses += 1;
                matched = Some(cached);
            }
        }

        self.guilds.insert(guild_id, new_map);

        if let Some(found) = matched {
            let mention = match found.inviter_id {
                Some(uid) => format!("<@{uid}>"),
                None => found.inviter_name.clone(),
            };
            info!(
                "[Invites] Detected join via code '{}' by {} (uses={})",
                found.code, found.inviter_name, found.uses
            );
            return ResolvedJoinInvite {
                inviter_mention: mention,
                inviter_name: found.inviter_name,
                code: found.code,
                uses: found.uses,
            };
        }

        if let Some(vanity_code) = ctx
            .cache
            .guild(guild_id)
            .and_then(|g| g.vanity_url_code.clone())
        {
            return ResolvedJoinInvite {
                inviter_mention: format!("Vanity URL `{vanity_code}`"),
                inviter_name: "Vanity URL".to_string(),
                code: vanity_code,
                uses: 0,
            };
        }

        ResolvedJoinInvite::default()
    }
}
