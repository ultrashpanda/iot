// iot/backend: devices.rs
// Copyright (C) 2026 iot/backend Project Contributors
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

use crate::{dbmodel, response};
use axum::extract::State;
use axum::http::StatusCode;

//####################
//# - Route
//####################
#[utoipa::path(
    method(get),
    path = "/devices",
    responses(
        (status = OK, description = "Success", body = response::Devices),
    ),
)]
#[tracing::instrument(level = tracing::Level::DEBUG)]
pub async fn get(
    State(db): State<sqlx::SqlitePool>,
) -> Result<axum::Json<response::Devices>, StatusCode> {
    // Read and parse devices from database into response::Devices.
    let devices =
        response::Devices::from_db(dbmodel::Device::read_all(&db).await.map_err(|err| {
            println!("\t Error[DB]: {err}");

            StatusCode::INTERNAL_SERVER_ERROR
        })?)
        .map_err(|errs| {
            for err in errs {
                println!("\t Error[Validate DB]: {err}");
            }

            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    tracing::debug!(?devices);

    // Return response::Devices as a JSON response.
    Ok(axum::Json(devices))
}
