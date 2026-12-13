use std::sync::Arc;
use std::time::Instant;

use anyhow::Result;

use crate::infra::{Database, SettingsStore};
use crate::services::{invites::InviteTracker, jtc::JoinToCreateService};

pub struct AppState {
    pub db: Arc<Database>,
    pub settings: Arc<SettingsStore>,
    pub jtc: JoinToCreateService,
    pub invites: InviteTracker,
    pub started_at: Instant,
}

impl AppState {
    pub fn initialize(db_path: &str) -> Result<Arc<Self>> {
        let db = Arc::new(Database::open(db_path)?);
        let settings = Arc::new(SettingsStore::load(Arc::clone(&db))?);
        let jtc = JoinToCreateService::new(Arc::clone(&settings), Arc::clone(&db));
        let invites = InviteTracker::new();

        Ok(Arc::new(Self {
            db,
            settings,
            jtc,
            invites,
            started_at: Instant::now(),
        }))
    }
}
