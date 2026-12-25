//! Links to a project's artifacts: `app_core::app::artifacts_links`.
//! Making one takes the bearer token alone, since a link opens files on
//! the server to whoever holds it. A file is then sent to anyone with
//! the link, as an `<img>`, an `<iframe>` or a browser sends no token.
//! Each is sent sandboxed, as in Code Reviewer, so an artifact's scripts
//! run on an opaque origin of their own, never as the signed-in pages;
//! a PDF is not, as no browser's viewer opens in a sandbox.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tower_http::services::ServeFile;
use uuid::Uuid;

use app_core::app::artifacts_links::{self, ArtifactsLink};
use app_core::app::server_state::ServerState;
use app_core::deployment::Deployment;

use crate::api_error::ApiError;
use crate::user_auth::CurrentUserFromBearerToken;

/// Scripts run, on an opaque origin with no cookie of the server's.
const SANDBOX_POLICY: &str =
    "sandbox allow-scripts allow-popups allow-downloads allow-forms allow-modals";

/// A link to the project's artifacts, see `artifacts_links::create`.
pub async fn create(
    State(deployment): State<Deployment>,
    State(state): State<Arc<ServerState>>,
    CurrentUserFromBearerToken(user): CurrentUserFromBearerToken,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ArtifactsLink>), ApiError> {
    let link = artifacts_links::create(&deployment, &user, &state.artifacts_links, id).await?;
    Ok((StatusCode::CREATED, Json(link)))
}

/// The file at the path under the link's token, sandboxed.
pub async fn file(
    State(state): State<Arc<ServerState>>,
    Path((token, path)): Path<(String, String)>,
    request: Request,
) -> Response {
    let mut response = match artifacts_links::file_of(&state.artifacts_links, &token, &path) {
        Ok(file) => match ServeFile::new(file).try_call(request).await {
            Ok(response) => response.into_response(),
            Err(error) => (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response(),
        },
        Err(_) => (StatusCode::NOT_FOUND, "No such artifact").into_response(),
    };
    let headers = response.headers_mut();
    // A browser's PDF viewer won't open in a sandbox, and a PDF runs no
    // script of the page's.
    let is_pdf = headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|content_type| content_type.as_bytes().starts_with(b"application/pdf"));
    if !is_pdf {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(SANDBOX_POLICY),
        );
    }
    // The sandboxed pages' origin is opaque, so reading a file beside
    // them is a cross-origin request; so is the app's, in Tauri.
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}
