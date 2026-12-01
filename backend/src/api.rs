// iot/backend: api.rs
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

mod devices;
mod health;

//####################
//# - struct: API Documentation
//####################
/// Auto-generated OpenAPI specification for this API.
#[derive(utoipa::OpenApi)]
#[openapi()]
struct ApiSpec;

//####################
//# - struct: API Router
//####################
/// Initialize an [`axum::Router`] for this API, including `/openapi.json` and Swagger.
#[tracing::instrument(level = tracing::Level::INFO)]
pub async fn init(
    db: sqlx::SqlitePool,
    cors_allowed_origins: impl IntoIterator<Item = &url::Url> + core::fmt::Debug,
) -> Result<axum::Router, axum::http::header::InvalidHeaderValue> {
    use axum::http::{HeaderValue, Method, header};
    use utoipa::OpenApi;

    // Construct & configure the API (router), and accompanying OpenAPI specification.
    let (api_router, openapi_spec) =
        utoipa_axum::router::OpenApiRouter::<sqlx::SqlitePool>::with_openapi(ApiSpec::openapi())
            // [Route] `/health`: Responds with "ok", verifying that the backend works.
            .routes(utoipa_axum::routes!(health::health))
            // [Route] `/devices`: Responds with JSON of devices
            .routes(utoipa_axum::routes!(devices::get))
            // [Security] Require CORS checks on all routes:
            // - Only allow requests from origins of given URLs.
            // - Only allow GET requests.
            // - Only allow use of the "content_type" HTTP header.
            .layer(
                tower_http::cors::CorsLayer::new()
                    .allow_origin(tower_http::cors::AllowOrigin::list(
                        cors_allowed_origins
                            .into_iter()
                            .map(|url| HeaderValue::try_from(url.origin().ascii_serialization()))
                            .collect::<Result<Vec<_>, _>>()?,
                    ))
                    .allow_methods([Method::GET])
                    .allow_headers([header::CONTENT_TYPE]),
            )
            .split_for_parts();

    // Merge OpenAPI & Swagger UI endpoints into the API router.
    let api_router = api_router
        .with_state(db)
        .merge(utoipa_swagger_ui::SwaggerUi::new("/swagger-ui").url("/openapi.json", openapi_spec));

    Ok(api_router)
}
