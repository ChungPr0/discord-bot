use std::sync::Arc;

use anyhow::Result;
use dashmap::DashMap;
use serenity::all::GuildId;
use tracing::info;

use crate::domain::{GuildSettings, GuildTemplates};
use crate::infra::Database;

pub struct SettingsStore {
    db: Arc<Database>,
    cache: DashMap<GuildId, GuildSettings>,
}

impl SettingsStore {
    pub fn load(db: Arc<Database>) -> Result<Self> {
        let cache = DashMap::new();
        let saved = db.load_all_guild_settings()?;
        for mut item in saved {
            item.emojis.ensure_defaults();
            if item.migrate_legacy_jtc() {
                db.save_guild_settings(&item)?;
                info!(
                    "Migrated legacy JTC configuration to jtc_hubs for guild {}",
                    item.guild_id
                );
            }
            cache.insert(GuildId::new(item.guild_id), item);
        }

        let store = Self { db, cache };

        if store.db.get_metadata("tpl_migrated_v24")?.is_none() {
            for mut entry in store.cache.iter_mut() {
                let gs = entry.value_mut();
                gs.welcome_dm_enabled = false;
                gs.templates = GuildTemplates::default();
                store.db.save_guild_settings(gs)?;
            }
            store.db.save_metadata("tpl_migrated_v24", Some("1"))?;
        }

        if store.db.get_metadata("tpl_jtc_v25")?.is_none() {
            const LEGACY_JTC_EN: &str = "> **Owner:** {owner} · **Limit:** {limit_state}\n> **Access:** {lock_state} · **Visibility:** {hide_state}\n> **Created:** {created}";
            const LEGACY_JTC_VI: &str = "> **Chủ phòng:** {owner} · **Giới hạn:** {limit_state}\n> **Trạng thái:** {lock_state} · **Hiển thị:** {hide_state}\n> **Tạo lúc:** {created}";

            for mut entry in store.cache.iter_mut() {
                let gs = entry.value_mut();
                let desc = gs.templates.jtc_panel.description.trim();
                if desc == LEGACY_JTC_EN || desc == LEGACY_JTC_VI {
                    gs.templates.jtc_panel.description =
                        GuildTemplates::default_jtc_panel(gs.language).description;
                    store.db.save_guild_settings(gs)?;
                }
            }
            store.db.save_metadata("tpl_jtc_v25", Some("1"))?;
        }

        info!(
            "Loaded dynamic settings for {} guild(s) from SQLite",
            store.cache.len()
        );
        Ok(store)
    }

    pub fn get(&self, guild_id: GuildId) -> GuildSettings {
        if let Some(existing) = self.cache.get(&guild_id) {
            return existing.clone();
        }
        GuildSettings::new(guild_id)
    }

    pub fn update<F>(&self, guild_id: GuildId, mutator: F) -> Result<GuildSettings>
    where
        F: FnOnce(&mut GuildSettings),
    {
        let mut current = self.get(guild_id);
        current.guild_id = guild_id.get();
        mutator(&mut current);
        current.emojis.ensure_defaults();
        self.db.save_guild_settings(&current)?;
        self.cache.insert(guild_id, current.clone());
        Ok(current)
    }
}
