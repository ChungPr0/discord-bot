use std::sync::Arc;
use std::time::Duration;

use serenity::all::{ActivityData, Context, OnlineStatus};
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use crate::state::AppState;

pub const PRESENCE_ROTATE_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PresenceSnapshot {
    pub guild_count: usize,
    pub member_count: u64,
    pub active_rooms: usize,
}

pub fn spawn_presence_rotator(ctx: Context, state: Arc<AppState>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(PRESENCE_ROTATE_INTERVAL);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut step: usize = 0;

        loop {
            ticker.tick().await;
            let snapshot = collect_snapshot(&ctx, &state);
            let activity = activity_for_step(step, snapshot);
            ctx.set_presence(Some(activity), OnlineStatus::Online);
            step = step.wrapping_add(1);
        }
    })
}

fn collect_snapshot(ctx: &Context, state: &AppState) -> PresenceSnapshot {
    let guild_ids = ctx.cache.guilds();
    let guild_count = guild_ids.len();
    let member_count = guild_ids
        .into_iter()
        .filter_map(|id| ctx.cache.guild(id).map(|guild| guild.member_count))
        .sum();
    let active_rooms = state.jtc.active_room_count();

    PresenceSnapshot {
        guild_count,
        member_count,
        active_rooms,
    }
}

pub fn activities_for_snapshot(snapshot: PresenceSnapshot) -> Vec<ActivityData> {
    let mut activities = vec![ActivityData::listening("/help"), member_activity(snapshot)];

    if snapshot.active_rooms > 0 {
        let room_label = pluralize(snapshot.active_rooms as u64, "voice room", "voice rooms");
        activities.push(ActivityData::watching(format!(
            "{} active {}",
            snapshot.active_rooms, room_label
        )));
    }

    activities.push(ActivityData::playing("/voice • /roles • /server"));
    activities
}

pub fn activity_for_step(step: usize, snapshot: PresenceSnapshot) -> ActivityData {
    let mut activities = activities_for_snapshot(snapshot);
    let idx = step % activities.len();
    activities.swap_remove(idx)
}

fn member_activity(snapshot: PresenceSnapshot) -> ActivityData {
    if snapshot.member_count == 0 {
        return ActivityData::watching("over the server");
    }

    let member_label = pluralize(snapshot.member_count, "member", "members");
    if snapshot.guild_count > 1 {
        ActivityData::watching(format!(
            "{} {} • {} servers",
            snapshot.member_count, member_label, snapshot.guild_count
        ))
    } else {
        ActivityData::watching(format!("{} {}", snapshot.member_count, member_label))
    }
}

fn pluralize(count: u64, singular: &'static str, plural: &'static str) -> &'static str {
    if count == 1 { singular } else { plural }
}

#[cfg(test)]
mod tests {
    use serenity::all::ActivityType;

    use super::*;

    #[test]
    fn rotates_through_all_presence_slots_and_wraps() {
        let snap = PresenceSnapshot {
            guild_count: 2,
            member_count: 150,
            active_rooms: 3,
        };

        let a0 = activity_for_step(0, snap);
        assert_eq!(a0.kind, ActivityType::Listening);
        assert_eq!(a0.name, "/help");

        let a1 = activity_for_step(1, snap);
        assert_eq!(a1.kind, ActivityType::Watching);
        assert_eq!(a1.name, "150 members • 2 servers");

        let a2 = activity_for_step(2, snap);
        assert_eq!(a2.kind, ActivityType::Watching);
        assert_eq!(a2.name, "3 active voice rooms");

        let a3 = activity_for_step(3, snap);
        assert_eq!(a3.kind, ActivityType::Playing);
        assert_eq!(a3.name, "/voice • /roles • /server");

        let a4 = activity_for_step(4, snap);
        assert_eq!(a4.kind, a0.kind);
        assert_eq!(a4.name, a0.name);
    }

    #[test]
    fn skips_voice_slot_when_idle_and_handles_singular_counts() {
        let empty = PresenceSnapshot::default();
        assert_eq!(activities_for_snapshot(empty).len(), 3);

        let m_empty = activity_for_step(1, empty);
        assert_eq!(m_empty.kind, ActivityType::Watching);
        assert_eq!(m_empty.name, "over the server");

        let p_empty = activity_for_step(2, empty);
        assert_eq!(p_empty.kind, ActivityType::Playing);
        assert_eq!(p_empty.name, "/voice • /roles • /server");

        let wrap_empty = activity_for_step(3, empty);
        assert_eq!(wrap_empty.kind, ActivityType::Listening);
        assert_eq!(wrap_empty.name, "/help");

        let single = PresenceSnapshot {
            guild_count: 1,
            member_count: 1,
            active_rooms: 1,
        };
        assert_eq!(activity_for_step(1, single).name, "1 member");
        assert_eq!(activity_for_step(2, single).name, "1 active voice room");
    }
}
