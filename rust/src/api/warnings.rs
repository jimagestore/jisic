//! `GET /api/warnings`: details for the Data warnings table. Settings session only.

use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};

use super::ApiError;
use crate::auth::SettingsSession;
use crate::secrets::SecretKind;
use crate::state::AppState;
use crate::store::{self, DataWarnings};

#[derive(Deserialize)]
pub struct Params {
    app: String,
}

#[derive(Serialize)]
pub struct Warnings {
    #[serde(flatten)]
    data: DataWarnings,
    missing_keys: Vec<SecretKind>,
}

pub async fn get(
    _: SettingsSession,
    State(state): State<AppState>,
    Query(params): Query<Params>,
) -> Result<Json<Warnings>, ApiError> {
    let data = store::get(&state, &params.app).ok_or(ApiError::NotFound)?;
    Ok(Json(Warnings {
        data: (*data.warnings).clone(),
        missing_keys: state.secrets.missing(data.app_id, &params.app),
    }))
}
