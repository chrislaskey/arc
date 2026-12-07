//! Logging in with Apple, Google and GitHub, see
//! `app_core::accounts::identities` and
//! `docs/design/accounts-sign-in-providers.md`. The sign-in page links to
//! `start`, which keeps the sign-in's state, PKCE verifier and nonce in
//! a short cookie of its own and sends the browser to the provider. The
//! provider sends it back to `callback`, a GET, or a POST from Apple,
//! which matches the state, has the provider prove who the person is,
//! and signs them in: the session cookie for the web, a device code for
//! the app that started it, or, signed in, the identity connected to
//! their account. Signed in, `list` and `delete` are the account page's
//! "Ways to log in".
//!
//! Every way the callback ends is a small page that moves the browser on
//! by itself. The session cookie is `SameSite=Strict`, and a browser
//! that came from the provider would not send it on a redirect; a
//! navigation the page starts is the site's own, so it does.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Form, Path, Query, State};
use axum::http::header::CACHE_CONTROL;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::{Cookie, SameSite};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use app_core::accounts::AccountError;
use app_core::accounts::identities::{self, ProviderIdentity, SignUp};
use app_core::data::accounts_tokens::Context;
use app_core::data::accounts_users_identities::Identity;
use app_core::deployment::Deployment;
use app_core::helpers::random;
use app_core::servers::settings::SettingsDocument;
use app_core::services::mailer::Mailer;
use app_core::services::sign_in_providers::{Authorize, Callback};

use crate::accounts::{sign_up_enabled, trial_user_of};
use crate::api_error::ApiError;
use crate::config::ServerUrl;
use crate::request_locale::RequestLocale;
use crate::state::AppState;
use crate::user_auth::{CurrentUser, is_localhost, signed_in_user_of, token_cookie};

/// The cookie a sign-in keeps between `start` and `callback`.
const FLOW_COOKIE: &str = "sign_in_provider";
/// How long a person has at the provider.
const FLOW_MINUTES: i64 = 10;

/// Where the browser goes once signed in, and on a failure.
const SIGN_IN_PAGE: &str = "/accounts/sign-in";
/// Where the browser goes once an identity is connected, or not.
const ACCOUNT_PAGE: &str = "/accounts/current/identities";

/// What the sign-in page starts a provider's sign-in with: a device's
/// challenge and how the code returns to it, when a device started it;
/// `connect` from the account page, signed in.
#[derive(Debug, Default, Deserialize)]
pub struct Start {
    pub challenge: Option<String>,
    pub app_port: Option<String>,
    pub app_scheme: Option<String>,
    #[serde(default)]
    pub connect: bool,
}

/// What the provider sends the browser back with.
#[derive(Debug, Default, Deserialize)]
pub struct Returned {
    pub code: Option<String>,
    pub state: Option<String>,
    /// The person said no, or the provider failed.
    pub error: Option<String>,
    /// Apple's, the person's name the first time.
    pub user: Option<String>,
}

/// What the sign-in keeps in the browser between the provider's two
/// steps, bound to it by the cookie.
#[derive(Debug, Serialize, Deserialize)]
struct Flow {
    state: String,
    pkce_verifier: String,
    nonce: String,
    #[serde(default)]
    device: Device,
    connect: bool,
}

/// A device that started the sign-in: its challenge, and how the page
/// returns the code to it, carried back to the sign-in page as they came.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Device {
    challenge: Option<String>,
    app_port: Option<String>,
    app_scheme: Option<String>,
}

impl Device {
    /// The device's values, each only in the shape the pages make it:
    /// the challenge hex, the port digits, the scheme a bundle id.
    fn checked(start: &Start) -> Device {
        let shaped = |value: &Option<String>, allowed: fn(char) -> bool| {
            value.clone().filter(|value| {
                !value.is_empty() && value.len() <= 128 && value.chars().all(allowed)
            })
        };
        Device {
            challenge: shaped(&start.challenge, |c| c.is_ascii_hexdigit()),
            app_port: shaped(&start.app_port, |c| c.is_ascii_digit()),
            app_scheme: shaped(&start.app_scheme, |c| {
                c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+')
            }),
        }
    }

    /// The query the sign-in page reads them back from.
    fn query(&self) -> Vec<(&'static str, &str)> {
        [
            ("challenge", &self.challenge),
            ("app_port", &self.app_port),
            ("app_scheme", &self.app_scheme),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.as_deref().map(|value| (name, value)))
        .collect()
    }
}

impl Flow {
    /// As a cookie's value: its JSON as hex, which needs no quoting.
    fn encoded(&self) -> String {
        serde_json::to_vec(self)
            .unwrap_or_default()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn decoded(value: &str) -> Option<Flow> {
        if !value.len().is_multiple_of(2) {
            return None;
        }
        let bytes: Option<Vec<u8>> = (0..value.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(value.get(at..at + 2)?, 16).ok())
            .collect();
        serde_json::from_slice(&bytes?).ok()
    }
}

/// Sends the browser to the provider, the sign-in's state kept in its
/// cookie.
pub async fn start(
    State(deployment): State<Deployment>,
    State(settings): State<Arc<SettingsDocument>>,
    State(server_url): State<ServerUrl>,
    Path(provider): Path<String>,
    Query(start): Query<Start>,
    headers: HeaderMap,
    jar: CookieJar,
) -> Result<Response, ApiError> {
    provider_enabled(&deployment, &settings, &provider)?;
    let flow = Flow {
        state: random::hex(32),
        pkce_verifier: random::hex(32),
        nonce: random::hex(16),
        device: Device::checked(&start),
        connect: start.connect,
    };
    let redirect_url = callback_url(&server_url, &provider);
    let url = deployment
        .sign_in_providers
        .authorize_url(
            &provider,
            &Authorize {
                redirect_url: &redirect_url,
                state: &flow.state,
                pkce_verifier: &flow.pkce_verifier,
                nonce: &flow.nonce,
            },
        )
        .map_err(|error| {
            tracing::warn!("sign-in with {provider}: {error}");
            ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
        })?;
    let jar = jar.add(flow_cookie(&provider, flow.encoded(), &headers));
    Ok((jar, Redirect::to(&url)).into_response())
}

/// The provider's GET back, Google's and GitHub's.
pub async fn callback(
    State(state): State<AppState>,
    RequestLocale(requested): RequestLocale,
    Path(provider): Path<String>,
    headers: HeaderMap,
    jar: CookieJar,
    Query(returned): Query<Returned>,
) -> Response {
    let context = CallbackContext::of(&state, requested, &provider, &headers);
    callback_of(&context, jar, returned).await
}

/// The provider's POST back, Apple's.
pub async fn callback_form(
    State(state): State<AppState>,
    RequestLocale(requested): RequestLocale,
    Path(provider): Path<String>,
    headers: HeaderMap,
    jar: CookieJar,
    Form(returned): Form<Returned>,
) -> Response {
    let context = CallbackContext::of(&state, requested, &provider, &headers);
    callback_of(&context, jar, returned).await
}

struct CallbackContext<'a> {
    deployment: &'a Deployment,
    mailer: &'a Mailer,
    settings: &'a SettingsDocument,
    server_url: &'a ServerUrl,
    requested: &'static str,
    provider: &'a str,
    headers: &'a HeaderMap,
}

impl<'a> CallbackContext<'a> {
    fn of(
        state: &'a AppState,
        requested: &'static str,
        provider: &'a str,
        headers: &'a HeaderMap,
    ) -> CallbackContext<'a> {
        CallbackContext {
            deployment: &state.deployment,
            mailer: &state.mailer,
            settings: &state.server_settings,
            server_url: &state.server_url,
            requested,
            provider,
            headers,
        }
    }
}

/// Why a provider's sign-in ended without one, as the pages name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    /// The cookie is gone or the state doesn't match: too slow, or not
    /// this browser's sign-in.
    Expired,
    /// The person said no at the provider.
    Cancelled,
    EmailNotVerified,
    SignUpsClosed,
    Suspended,
    IdentityTaken,
    /// The provider, or this server, failed.
    Failed,
}

impl Failure {
    fn code(self) -> &'static str {
        match self {
            Failure::Expired => "expired",
            Failure::Cancelled => "cancelled",
            Failure::EmailNotVerified => "email_not_verified",
            Failure::SignUpsClosed => "sign_ups_closed",
            Failure::Suspended => "suspended",
            Failure::IdentityTaken => "identity_taken",
            Failure::Failed => "failed",
        }
    }

    fn of(error: &AccountError, provider: &str) -> Failure {
        match error {
            AccountError::ProviderEmailNotVerified { .. } => Failure::EmailNotVerified,
            AccountError::SignUpsClosed => Failure::SignUpsClosed,
            AccountError::Suspended => Failure::Suspended,
            AccountError::IdentityTaken => Failure::IdentityTaken,
            other => {
                tracing::warn!("sign-in with {provider}: {other}");
                Failure::Failed
            }
        }
    }
}

async fn callback_of(
    context: &CallbackContext<'_>,
    jar: CookieJar,
    returned: Returned,
) -> Response {
    let flow = jar
        .get(FLOW_COOKIE)
        .and_then(|cookie| Flow::decoded(cookie.value()));
    let jar = jar.remove(Cookie::build(FLOW_COOKIE).path(flow_path(context.provider)));
    let Some(flow) = flow else {
        return moved_on(
            jar,
            &failure_url(
                &Device::default(),
                false,
                context.provider,
                Failure::Expired,
            ),
        );
    };
    match signed_in(context, &jar, &flow, returned).await {
        Ok(SignedIn::Session(token)) => {
            let keep_for = time::Duration::seconds(Context::Session.validity().num_seconds());
            let jar = jar.add(token_cookie(&token, context.headers, Some(keep_for)));
            moved_on(jar, &format!("{SIGN_IN_PAGE}?signed_in=1"))
        }
        Ok(SignedIn::Device(code)) => {
            let mut query = flow.device.query();
            query.push(("device_code", &code));
            moved_on(jar, &url_with(SIGN_IN_PAGE, &query))
        }
        Ok(SignedIn::Connected) => moved_on(
            jar,
            &format!("{ACCOUNT_PAGE}?connected={}", context.provider),
        ),
        Err(failure) => {
            let url = failure_url(&flow.device, flow.connect, context.provider, failure);
            moved_on(jar, &url)
        }
    }
}

enum SignedIn {
    Session(String),
    Device(String),
    Connected,
}

async fn signed_in(
    context: &CallbackContext<'_>,
    jar: &CookieJar,
    flow: &Flow,
    returned: Returned,
) -> Result<SignedIn, Failure> {
    if returned.state.as_deref() != Some(flow.state.as_str()) {
        return Err(Failure::Expired);
    }
    if let Some(error) = &returned.error {
        tracing::info!(
            "sign-in with {}: the provider answered {error}",
            context.provider
        );
        return Err(Failure::Cancelled);
    }
    let code = returned.code.as_deref().ok_or(Failure::Failed)?;
    provider_enabled(context.deployment, context.settings, context.provider)
        .map_err(|_| Failure::Failed)?;
    let redirect_url = callback_url(context.server_url, context.provider);
    let identity = context
        .deployment
        .sign_in_providers
        .identity_of(
            context.provider,
            &Callback {
                code,
                redirect_url: &redirect_url,
                pkce_verifier: &flow.pkce_verifier,
                nonce: &flow.nonce,
                apple_user: returned.user.as_deref(),
            },
        )
        .await
        .map_err(|error| {
            tracing::warn!("sign-in with {}: {error}", context.provider);
            Failure::Failed
        })?;
    finished(context, jar, flow, &identity)
        .await
        .map_err(|error| Failure::of(&error, context.provider))
}

/// The identity signed in, or connected, as the flow asked.
async fn finished(
    context: &CallbackContext<'_>,
    jar: &CookieJar,
    flow: &Flow,
    identity: &ProviderIdentity,
) -> Result<SignedIn, AccountError> {
    let deployment = context.deployment;
    let sign_up_is_enabled = sign_up_enabled(context.settings).is_ok();
    if flow.connect {
        let user = signed_in_user_of(deployment, jar)
            .await
            .ok()
            .flatten()
            .ok_or(AccountError::SignInExpired)?;
        identities::connect(
            deployment,
            context.mailer,
            &user,
            identity,
            context.requested,
        )
        .await?;
        return Ok(SignedIn::Connected);
    }
    if let Some(challenge) = &flow.device.challenge {
        let device_code = identities::sign_in_for_device(
            deployment,
            context.mailer,
            identity,
            sign_up_is_enabled,
            challenge,
            context.requested,
        )
        .await?;
        return Ok(SignedIn::Device(device_code.code));
    }
    let trial = if sign_up_is_enabled {
        trial_user_of(deployment, jar).await.ok().flatten()
    } else {
        None
    };
    let sign_up = match (&trial, sign_up_is_enabled) {
        (Some(trial), _) => SignUp::FromTrial(trial),
        (None, true) => SignUp::Enabled,
        (None, false) => SignUp::Disabled,
    };
    let session = identities::sign_in(
        deployment,
        context.mailer,
        identity,
        sign_up,
        context.requested,
    )
    .await?;
    Ok(SignedIn::Session(session.token))
}

/// `GET /api/accounts/current/identities`: the signed-in user's
/// identities, oldest first.
pub async fn list(
    State(deployment): State<Deployment>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Vec<Identity>>, ApiError> {
    Ok(Json(identities::list(&deployment, &user).await?))
}

/// `DELETE /api/accounts/current/identities/{id}`: one of them
/// disconnected, and revoked at its provider when it is Apple's. On a
/// server that takes no codes, the account keeps a way in.
pub async fn delete(
    State(deployment): State<Deployment>,
    State(settings): State<Arc<SettingsDocument>>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Identity>, ApiError> {
    let sign_in_code_enabled = settings.settings.accounts_sign_in_code;
    let deleted = identities::delete(&deployment, &user, id, sign_in_code_enabled).await?;
    deployment.sign_in_providers.revoke(&deleted).await;
    Ok(Json(deleted))
}

/// A 404 unless the server's settings enable the provider and it has
/// its credentials.
fn provider_enabled(
    deployment: &Deployment,
    settings: &SettingsDocument,
    provider: &str,
) -> Result<(), ApiError> {
    let enabled = settings
        .settings
        .accounts_sign_in_providers()
        .contains(&provider);
    if enabled && deployment.sign_in_providers.has(provider) {
        Ok(())
    } else {
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "This server does not log in this way",
        ))
    }
}

/// Where the provider sends the browser back, as registered with it.
pub fn callback_url(server_url: &ServerUrl, provider: &str) -> String {
    format!(
        "{}{}/callback",
        server_url.0.trim_end_matches('/'),
        flow_path(provider)
    )
}

fn flow_path(provider: &str) -> String {
    format!("/api/accounts/sign-in/providers/{provider}")
}

/// The flow's cookie, sent only to the provider's routes. Apple posts
/// back from its own site, which only a `SameSite=None` cookie goes
/// with; that needs TLS, so on localhost, where Apple can't be tried,
/// it is `Lax`.
fn flow_cookie(provider: &str, value: String, headers: &HeaderMap) -> Cookie<'static> {
    let local = is_localhost(headers);
    Cookie::build((FLOW_COOKIE, value))
        .path(flow_path(provider))
        .http_only(true)
        .secure(!local)
        .same_site(if local { SameSite::Lax } else { SameSite::None })
        .max_age(time::Duration::minutes(FLOW_MINUTES))
        .build()
}

fn failure_url(device: &Device, connect: bool, provider: &str, failure: Failure) -> String {
    if connect {
        return url_with(
            ACCOUNT_PAGE,
            &[("provider", provider), ("sign_in_error", failure.code())],
        );
    }
    let mut query = device.query();
    query.push(("provider", provider));
    query.push(("sign_in_error", failure.code()));
    url_with(SIGN_IN_PAGE, &query)
}

/// The path with the query; every value is already URL-safe, see
/// `Device::checked`.
fn url_with(path: &str, query: &[(&str, &str)]) -> String {
    let query: Vec<String> = query
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    format!("{path}?{}", query.join("&"))
}

/// A page that moves the browser on to the URL by itself, with no words
/// to read.
fn moved_on(jar: CookieJar, url: &str) -> Response {
    let url = url.replace('&', "&amp;").replace('"', "&quot;");
    let page = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"refresh\" content=\"0;url={url}\"></head><body></body></html>"
    );
    (jar, [(CACHE_CONTROL, "no-store")], Html(page)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identities_the_flow_survives_its_cookie() {
        let flow = Flow {
            state: "s".to_string(),
            pkce_verifier: "v".to_string(),
            nonce: "n".to_string(),
            device: Device::checked(&Start {
                challenge: Some("abc123".to_string()),
                app_port: Some("4321".to_string()),
                app_scheme: Some("com.example.app".to_string()),
                connect: false,
            }),
            connect: false,
        };
        let decoded = Flow::decoded(&flow.encoded()).expect("decoded");
        assert_eq!(decoded.state, "s");
        assert_eq!(decoded.device.app_port.as_deref(), Some("4321"));
        assert!(Flow::decoded("zz").is_none());
        assert!(Flow::decoded("abc").is_none());
    }

    #[test]
    fn identities_take_a_device_only_in_the_shapes_the_pages_make() {
        let device = Device::checked(&Start {
            challenge: Some("not hex!".to_string()),
            app_port: Some("12a".to_string()),
            app_scheme: Some("javascript:alert(1)".to_string()),
            connect: false,
        });
        assert!(device.query().is_empty());
    }
}
