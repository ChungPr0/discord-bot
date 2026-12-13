use chrono::{DateTime, FixedOffset, Utc};

pub fn now_formatted() -> String {
    let offset = FixedOffset::east_opt(7 * 3600).expect("Valid UTC+7 offset");
    let now_local: DateTime<FixedOffset> = Utc::now().with_timezone(&offset);
    now_local.format("%Y-%m-%d %H:%M").to_string()
}

pub fn now_unix() -> i64 {
    Utc::now().timestamp()
}

pub fn format_uptime(total_secs: u64) -> String {
    let days = total_secs / 86_400;
    let hours = (total_secs % 86_400) / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;

    if days > 0 {
        format!("{days}d {hours}h {mins}m {secs}s")
    } else if hours > 0 {
        format!("{hours}h {mins}m {secs}s")
    } else if mins > 0 {
        format!("{mins}m {secs}s")
    } else {
        format!("{secs}s")
    }
}

pub fn process_memory_mb() -> Option<f64> {
    memory_stats::memory_stats().map(|stats| stats.physical_mem as f64 / (1024.0 * 1024.0))
}
