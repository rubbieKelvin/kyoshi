use crate::bus::EventBus;
use crate::config::QuotaConfig;
use crate::storage::{Result, Storage};
use kyoshi_core::{Event, QuotaState};
use std::sync::{Arc, Mutex};

/// YouTube API costs, in quota units.
pub const COST_INSERT: u32 = 20;
pub const COST_DELETE: u32 = 20;
pub const COST_STREAM_LIST: u32 = 5;
pub const COST_LIST: u32 = 1;
pub const COST_MODERATOR_INSERT: u32 = 50;

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;

// Civil-date maths after Howard Hinnant's algorithms.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    return era * 146_097 + doe - 719_468;
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    return (y, m, d);
}

/// Day of the week for a day count since 1970-01-01, with 0 = Sunday.
fn weekday(days: i64) -> i64 {
    return (days + 4).rem_euclid(7);
}

/// The nth (1-based) Sunday of a month, as a day count.
fn nth_sunday(y: i64, m: i64, n: i64) -> i64 {
    let first = days_from_civil(y, m, 1);
    let to_first_sunday = (7 - weekday(first)) % 7;
    return first + to_first_sunday + (n - 1) * 7;
}

/// Whether US daylight saving time is in force at a Pacific local time (given as ms since the epoch
/// on the local clock). It runs from the second Sunday of March to the first Sunday of November, 02:00.
fn is_dst(local_ms: i64) -> bool {
    let (year, _, _) = civil_from_days(local_ms.div_euclid(DAY_MS));
    let start = nth_sunday(year, 3, 2) * DAY_MS + 2 * HOUR_MS;
    let end = nth_sunday(year, 11, 1) * DAY_MS + 2 * HOUR_MS;
    return local_ms >= start && local_ms < end;
}

/// Offset of Pacific time from UTC, in ms, at a UTC instant.
fn pacific_offset_ms(utc_ms: i64) -> i64 {
    let standard_local = utc_ms - 8 * HOUR_MS;
    return if is_dst(standard_local) {
        -7 * HOUR_MS
    } else {
        -8 * HOUR_MS
    };
}

/// The Pacific-time date, which is the day YouTube's quota is counted against.
pub fn pacific_day(utc_ms: i64) -> String {
    let local = utc_ms + pacific_offset_ms(utc_ms);
    let (y, m, d) = civil_from_days(local.div_euclid(DAY_MS));
    return format!("{y:04}-{m:02}-{d:02}");
}

/// When the current quota day ends: the next midnight in Pacific time, as a UTC instant.
pub fn next_reset_ms(utc_ms: i64) -> i64 {
    let local = utc_ms + pacific_offset_ms(utc_ms);
    let next_local_midnight = (local.div_euclid(DAY_MS) + 1) * DAY_MS;
    // The DST switch happens at 02:00, so the offset at midnight is the one in force just before.
    let offset = if is_dst(next_local_midnight) {
        -7 * HOUR_MS
    } else {
        -8 * HOUR_MS
    };
    return next_local_midnight - offset;
}

/// Counts quota units spent per Pacific day and decides whether the bot may still reply.
#[derive(Clone)]
pub struct Quota {
    storage: Storage,
    bus: EventBus,
    cfg: Arc<Mutex<QuotaConfig>>,
}

impl Quota {
    pub fn new(storage: Storage, bus: EventBus, cfg: QuotaConfig) -> Self {
        return Self {
            storage,
            bus,
            cfg: Arc::new(Mutex::new(cfg)),
        };
    }

    fn config(&self) -> QuotaConfig {
        return self.cfg.lock().unwrap_or_else(|e| e.into_inner()).clone();
    }

    /// Takes effect at once; the usage already counted stays.
    pub fn set_config(&self, cfg: QuotaConfig) {
        *self.cfg.lock().unwrap_or_else(|e| e.into_inner()) = cfg;
    }

    /// Tells listeners the state again, after the budget or reserve changed.
    pub async fn republish(&self, now_ms: i64) {
        self.publish(now_ms).await;
    }

    pub async fn state(&self, now_ms: i64) -> Result<QuotaState> {
        let used = self.storage.quota_used(&pacific_day(now_ms)).await?;
        let cfg = self.config();
        return Ok(QuotaState {
            used,
            budget: cfg.daily_budget,
            reserve: cfg.reserve,
            resets_at_ms: next_reset_ms(now_ms),
        });
    }

    /// Records units spent and tells listeners the new state.
    pub async fn record(&self, units: u32, now_ms: i64) {
        match self
            .storage
            .add_quota_usage(&pacific_day(now_ms), units)
            .await
        {
            Ok(_) => self.publish(now_ms).await,
            Err(e) => tracing::error!("recording quota use: {e}"),
        }

        if let Err(e) = self.storage.add_open_session_quota(units).await {
            tracing::error!("recording the session's quota use: {e}");
        }
    }

    /// The API said the quota is gone, whatever our own count says.
    pub async fn mark_exhausted(&self, now_ms: i64) {
        match self
            .storage
            .raise_quota_usage(&pacific_day(now_ms), self.config().daily_budget)
            .await
        {
            Ok(_) => self.publish(now_ms).await,
            Err(e) => tracing::error!("recording quota exhaustion: {e}"),
        }
    }

    ///
    /// Whether `cost` units can be spent while keeping the reserve.
    pub async fn allow(&self, cost: u32, now_ms: i64) -> bool {
        return match self.state(now_ms).await {
            Ok(s) => s.remaining().saturating_sub(cost) >= s.reserve,
            Err(e) => {
                tracing::error!("reading quota: {e}");
                false
            }
        };
    }

    async fn publish(&self, now_ms: i64) {
        if let Ok(state) = self.state(now_ms).await {
            self.bus.publish(Event::QuotaChanged { state });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-11-21T12:00:00Z
    const NOV_21: i64 = 1_795_262_400_000;

    fn ms(y: i64, m: i64, d: i64, hh: i64, mm: i64) -> i64 {
        return days_from_civil(y, m, d) * DAY_MS + hh * HOUR_MS + mm * 60_000;
    }

    #[test]
    fn civil_date_maths_roundtrips() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(
            civil_from_days(days_from_civil(2026, 11, 21)),
            (2026, 11, 21)
        );
        assert_eq!(civil_from_days(days_from_civil(2028, 2, 29)), (2028, 2, 29));
        assert_eq!(ms(2026, 11, 21, 12, 0), NOV_21);
        assert_eq!(
            weekday(days_from_civil(2026, 11, 22)),
            0,
            "2026-11-22 is a Sunday"
        );
    }

    #[test]
    fn us_dst_boundaries_for_2026() {
        assert_eq!(civil_from_days(nth_sunday(2026, 3, 2)), (2026, 3, 8));
        assert_eq!(civil_from_days(nth_sunday(2026, 11, 1)), (2026, 11, 1));
    }

    #[test]
    fn quota_day_in_winter_rolls_over_at_08_00_utc() {
        assert_eq!(pacific_day(ms(2026, 11, 21, 12, 0)), "2026-11-21");
        assert_eq!(pacific_day(ms(2026, 11, 22, 7, 59)), "2026-11-21");
        assert_eq!(pacific_day(ms(2026, 11, 22, 8, 0)), "2026-11-22");
        assert_eq!(
            next_reset_ms(ms(2026, 11, 21, 12, 0)),
            ms(2026, 11, 22, 8, 0)
        );
    }

    #[test]
    fn quota_day_in_summer_rolls_over_at_07_00_utc() {
        assert_eq!(pacific_day(ms(2026, 7, 1, 6, 59)), "2026-06-30");
        assert_eq!(pacific_day(ms(2026, 7, 1, 7, 0)), "2026-07-01");
        assert_eq!(next_reset_ms(ms(2026, 7, 1, 12, 0)), ms(2026, 7, 2, 7, 0));
    }

    #[test]
    fn resets_across_the_dst_changes_use_the_right_offset() {
        // Spring forward on 2026-03-08: midnight on the 9th is already PDT (UTC-7).
        assert_eq!(next_reset_ms(ms(2026, 3, 8, 9, 59)), ms(2026, 3, 9, 7, 0));
        assert_eq!(pacific_day(ms(2026, 3, 8, 9, 59)), "2026-03-08");
        // Fall back on 2026-11-01: midnight on the 2nd is PST (UTC-8).
        assert_eq!(next_reset_ms(ms(2026, 11, 1, 12, 0)), ms(2026, 11, 2, 8, 0));
        // Reset times are always the start of the next quota day.
        for t in [
            ms(2026, 3, 8, 9, 59),
            ms(2026, 11, 1, 12, 0),
            ms(2026, 12, 31, 23, 0),
        ] {
            let r = next_reset_ms(t);
            assert_ne!(pacific_day(r - 1), pacific_day(r));
            assert!(r > t && r - t <= DAY_MS + HOUR_MS);
        }
    }

    async fn quota(budget: u32, reserve: u32) -> (Quota, tokio::sync::broadcast::Receiver<Event>) {
        let bus = EventBus::new();
        let rx = bus.subscribe();
        let q = Quota::new(
            Storage::open_memory().await.unwrap(),
            bus,
            QuotaConfig {
                daily_budget: budget,
                reserve,
            },
        );
        return (q, rx);
    }

    #[tokio::test]
    async fn records_publish_and_accumulate_within_a_day_but_reset_on_the_next() {
        let (q, mut rx) = quota(10_000, 1_000).await;
        let day1 = ms(2026, 11, 21, 12, 0);
        q.record(COST_STREAM_LIST, day1).await;
        q.record(COST_INSERT, day1 + 1000).await;
        let Event::QuotaChanged { state } = rx.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(state.used, 5);
        let s = q.state(day1).await.unwrap();
        assert_eq!(
            (s.used, s.remaining(), s.resets_at_ms),
            (25, 9_975, ms(2026, 11, 22, 8, 0))
        );
        assert_eq!(
            q.state(ms(2026, 11, 22, 8, 0)).await.unwrap().used,
            0,
            "fresh budget after midnight Pacific"
        );
    }

    #[tokio::test]
    async fn replies_are_refused_when_they_would_cut_into_the_reserve() {
        let (q, _rx) = quota(1_000, 100).await;
        let t = ms(2026, 11, 21, 12, 0);
        assert!(q.allow(COST_INSERT, t).await);
        q.record(880, t).await;
        assert!(
            q.allow(COST_INSERT, t).await,
            "20 left above the reserve: exactly one more reply"
        );
        q.record(20, t).await;
        assert!(!q.allow(COST_INSERT, t).await);
        assert!(
            q.allow(COST_INSERT, ms(2026, 11, 22, 8, 0)).await,
            "allowed again after the reset"
        );
    }

    #[tokio::test]
    async fn exhaustion_reported_by_the_api_blocks_replies() {
        let (q, _rx) = quota(10_000, 1_000).await;
        let t = ms(2026, 11, 21, 12, 0);
        q.mark_exhausted(t).await;
        assert!(!q.allow(COST_INSERT, t).await);
        assert_eq!(q.state(t).await.unwrap().remaining(), 0);
    }
}
