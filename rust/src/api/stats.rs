//! `GET /api/stats`: numbers of the report period and of the period before it.

use axum::Json;
use axum::extract::{Query, State};
use chrono::{DateTime, Days, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

use super::ApiError;
use crate::auth::ReportSession;
use crate::counting::prepare::minutes_since_2000;
use crate::counting::{Cycle, Plans, Stats, series};
use crate::state::AppState;
use crate::store;

/// Days are inclusive and follow the clock of the viewer.
#[derive(Debug, Deserialize)]
pub struct Range {
    pub app: String,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub tz: String,
}

pub fn check_days(from: NaiveDate, to: NaiveDate) -> Result<(), ApiError> {
    if from > to {
        return Err(ApiError::BadRequest("`from` is after `to`.".into()));
    }
    let first = NaiveDate::from_ymd_opt(2000, 1, 2).unwrap();
    let last = NaiveDate::from_ymd_opt(2100, 1, 1).unwrap();
    if from < first || to > last {
        return Err(ApiError::BadRequest("Date out of range.".into()));
    }
    Ok(())
}

impl Range {
    pub fn check(&self) -> Result<Tz, ApiError> {
        check_days(self.from, self.to)?;
        self.tz
            .parse()
            .map_err(|_| ApiError::BadRequest(format!("Unknown time zone {}.", self.tz)))
    }
}

/// Start of a local day, in minutes since 2000-01-01 UTC.
pub fn day_start(day: NaiveDate, tz: Tz) -> u32 {
    minutes_since_2000(day_start_utc(day, tz).timestamp())
}

pub fn day_start_utc(day: NaiveDate, tz: Tz) -> DateTime<Utc> {
    let midnight = day.and_hms_opt(0, 0, 0).unwrap();
    // Some zones skip midnight when daylight saving starts: take the first
    // time that exists on that day.
    (0..=4)
        .find_map(|half_hours| {
            tz.from_local_datetime(&(midnight + chrono::TimeDelta::minutes(30 * half_hours)))
                .earliest()
        })
        .map_or_else(|| Utc.from_utc_datetime(&midnight), |t| t.to_utc())
}

#[derive(Serialize)]
pub struct PlanInfo {
    code: String,
    name: String,
    cycle: Cycle,
    /// A free plan never counts as a subscription.
    free: bool,
}

#[derive(Serialize)]
pub struct PackInfo {
    code: String,
    name: String,
}

/// Labels for the plan and pack indexes used in `Stats`.
pub fn labels(plans: &Plans) -> (Vec<PlanInfo>, Vec<PackInfo>) {
    let subs = plans
        .subs
        .iter()
        .map(|p| PlanInfo {
            code: p.code.clone(),
            name: p.name.clone(),
            cycle: p.cycle,
            free: p.is_free(),
        })
        .collect();
    let packs = plans
        .packs
        .iter()
        .map(|p| PackInfo {
            code: p.code.clone(),
            name: p.name.clone(),
        })
        .collect();
    (subs, packs)
}

#[derive(Serialize)]
pub struct Answer {
    data_version: u64,
    plans: Vec<PlanInfo>,
    packs: Vec<PackInfo>,
    current: Stats,
    prev: Stats,
}

pub async fn get(
    _: ReportSession,
    State(state): State<AppState>,
    Query(range): Query<Range>,
) -> Result<Json<Answer>, ApiError> {
    let tz = range.check()?;
    let data = store::get(&state, &range.app).ok_or(ApiError::NotFound)?;
    let days = Days::new((range.to - range.from).num_days().unsigned_abs() + 1);
    let edges = [range.from - days, range.from, range.to + Days::new(1)].map(|d| day_start(d, tz));
    let (plans, packs) = labels(&data.plans);
    let data_version = data.data_version;
    let mut columns = tokio::task::spawn_blocking(move || {
        series(&data.events, &data.plans, &data.excluded, &edges)
    })
    .await?;
    let current = columns.pop().unwrap_or_default();
    let prev = columns.pop().unwrap_or_default();
    Ok(Json(Answer {
        data_version,
        plans,
        packs,
        current,
        prev,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn day_starts_follow_the_time_zone() {
        let utc = day_start(day("2026-11-01"), Tz::UTC);
        let hanoi = day_start(day("2026-11-01"), Tz::Asia__Ho_Chi_Minh);
        assert_eq!(utc - hanoi, 7 * 60);
        // Daylight saving ends on this day in New York, so it has 25 hours.
        let ny = |d| day_start(day(d), Tz::America__New_York);
        assert_eq!(ny("2026-11-02") - ny("2026-11-01"), 25 * 60);
        // Midnight does not exist on this day in Chile.
        let cl = |d| day_start(day(d), Tz::America__Santiago);
        assert_eq!(cl("2026-09-07") - cl("2026-09-06"), 23 * 60);
    }
}
