//! `GET /api/series`: numbers per sub-interval, for the trend charts.

use axum::Json;
use axum::extract::{Query, State};
use chrono::{Datelike, Days, Months, NaiveDate};
use serde::{Deserialize, Serialize};

use super::ApiError;
use super::stats::{PackInfo, PlanInfo, Range, day_start, labels};
use crate::auth::ReportSession;
use crate::counting::{Stats, series};
use crate::state::AppState;
use crate::store;

/// Same limit as the charts.
const MAX_COLUMNS: usize = 62;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Day,
    #[serde(rename = "3d")]
    ThreeDays,
    Week,
    Month,
    Quarter,
    Year,
}

/// First day of every column, then the day after the last one. The first and
/// last column may be partial. `None` when there are too many columns.
fn columns(from: NaiveDate, to: NaiveDate, group: Group) -> Option<Vec<NaiveDate>> {
    let end = to + Days::new(1);
    let mut starts = vec![from];
    loop {
        let day = *starts.last()?;
        let next = match group {
            Group::Day => day + Days::new(1),
            Group::ThreeDays => day + Days::new(3),
            Group::Week => {
                day + Days::new(7 - u64::from(day.weekday().num_days_from_monday()))
            }
            Group::Month => day.with_day(1)? + Months::new(1),
            Group::Quarter => day.with_day(1)? + Months::new(3 - day.month0() % 3),
            Group::Year => NaiveDate::from_ymd_opt(day.year() + 1, 1, 1)?,
        };
        if next >= end {
            starts.push(end);
            return Some(starts);
        }
        if starts.len() == MAX_COLUMNS {
            return None;
        }
        starts.push(next);
    }
}

pub fn columns_or_error(
    from: NaiveDate,
    to: NaiveDate,
    group: Group,
) -> Result<Vec<NaiveDate>, ApiError> {
    columns(from, to, group)
        .ok_or_else(|| ApiError::BadRequest(format!("More than {MAX_COLUMNS} columns.")))
}

#[derive(Deserialize)]
pub struct GroupParam {
    group: Group,
}

#[derive(Serialize)]
pub struct Column {
    /// Inclusive days.
    from: NaiveDate,
    to: NaiveDate,
    stats: Stats,
}

#[derive(Serialize)]
pub struct Answer {
    data_version: u64,
    plans: Vec<PlanInfo>,
    packs: Vec<PackInfo>,
    columns: Vec<Column>,
}

pub async fn get(
    _: ReportSession,
    State(state): State<AppState>,
    Query(range): Query<Range>,
    Query(GroupParam { group }): Query<GroupParam>,
) -> Result<Json<Answer>, ApiError> {
    let tz = range.check()?;
    let data = store::get(&state, &range.app).ok_or(ApiError::NotFound)?;
    let days = columns_or_error(range.from, range.to, group)?;
    let edges: Vec<u32> = days.iter().map(|&d| day_start(d, tz)).collect();
    let (plans, packs) = labels(&data.plans);
    let data_version = data.data_version;
    let stats = tokio::task::spawn_blocking(move || {
        series(&data.events, &data.plans, &data.excluded, &edges)
    })
    .await?;
    let columns = days
        .windows(2)
        .zip(stats)
        .map(|(d, stats)| Column {
            from: d[0],
            to: d[1] - Days::new(1),
            stats,
        })
        .collect();
    Ok(Json(Answer {
        data_version,
        plans,
        packs,
        columns,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cols(from: &str, to: &str, group: Group) -> Option<Vec<String>> {
        let days = columns(from.parse().unwrap(), to.parse().unwrap(), group)?;
        Some(days.iter().map(ToString::to_string).collect())
    }

    #[test]
    fn columns_follow_the_calendar() {
        // 2026-11-01 is a Sunday, so the first week has one day.
        assert_eq!(
            cols("2026-11-01", "2026-11-10", Group::Week).unwrap(),
            ["2026-11-01", "2026-11-02", "2026-11-09", "2026-11-11"]
        );
        assert_eq!(
            cols("2026-11-01", "2026-11-07", Group::ThreeDays).unwrap(),
            ["2026-11-01", "2026-11-04", "2026-11-07", "2026-11-08"]
        );
        assert_eq!(
            cols("2025-12-15", "2026-02-03", Group::Month).unwrap(),
            ["2025-12-15", "2026-01-01", "2026-02-01", "2026-02-04"]
        );
        assert_eq!(
            cols("2025-11-30", "2026-04-01", Group::Quarter).unwrap(),
            ["2025-11-30", "2026-01-01", "2026-04-01", "2026-04-02"]
        );
        assert_eq!(
            cols("2025-11-30", "2026-04-01", Group::Year).unwrap(),
            ["2025-11-30", "2026-01-01", "2026-04-02"]
        );
        assert_eq!(cols("2026-11-01", "2026-11-01", Group::Day).unwrap().len(), 2);
    }

    #[test]
    fn at_most_62_columns() {
        assert_eq!(cols("2026-07-01", "2026-08-31", Group::Day).unwrap().len(), 63);
        assert_eq!(cols("2026-07-01", "2026-09-01", Group::Day), None);
    }
}
