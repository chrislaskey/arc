//! Logging in with Apple, Google and GitHub through the routes, each
//! provider a fake one on this machine that answers as the real one
//! does: tokens for a good code, its keys, GitHub's API.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use axum::body::Body;
use axum::extract::{Form, State};
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use http_body_util::BodyExt;
use secrecy::SecretString;
use serde_json::{Value, json};
use tower::ServiceExt;

use app_core::accounts::identities;
use app_core::app::server_settings::ServerSettings;
use app_core::services::sign_in_providers::apple::{self, Apple};
use app_core::services::sign_in_providers::github::{self, GitHub};
use app_core::services::sign_in_providers::google::{self, Google};
use app_core::services::sign_in_providers::{SignInProviders, test_keys};

use super::{TestRouter, send_with, test_router_with_sign_in_providers};
use crate::config::TrialUsersMax;

const GOOD_CODE: &str = "good-code";
const GOOGLE_CLIENT: &str = "google-client";
const APPLE_CLIENT: &str = "com.example.web";

/// What the fake providers answer, which a test sets.
#[derive(Default)]
struct Answers {
    /// The claims of the next `id_token`, the nonce filled in by `nonce`.
    claims: Value,
    github_emails: Value,
    revoked: Vec<String>,
}

type Shared = Arc<Mutex<Answers>>;

fn answers(shared: &Shared) -> std::sync::MutexGuard<'_, Answers> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The fake providers, served on a port of their own: their address.
async fn fake_providers(shared: Shared) -> String {
    let app = Router::new()
        .route("/keys", get(|| async { Json(test_keys::published()) }))
        .route("/google/token", post(token))
        .route("/apple/token", post(token))
        .route("/apple/revoke", post(revoke))
        .route(
            "/github/token",
            post(|Form(form): Form<HashMap<String, String>>| async move {
                if form.get("code").map(String::as_str) != Some(GOOD_CODE) {
                    return (StatusCode::BAD_REQUEST, Json(json!({"error": "bad_verification_code"})))
                        .into_response();
                }
                Json(json!({"access_token": "github-token", "token_type": "bearer", "scope": "read:user,user:email"}))
                    .into_response()
            }),
        )
        .route(
            "/github/api/user",
            get(|| async { Json(json!({"id": 4242, "login": "octocat", "name": null})) }),
        )
        .route(
            "/github/api/user/emails",
            get(|State(shared): State<Shared>| async move {
                Json(answers(&shared).github_emails.clone())
            }),
        )
        .with_state(shared);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{address}")
}

/// Google's and Apple's token endpoint: tokens for the good code with a
/// PKCE verifier, the `id_token` signed with the test key.
async fn token(
    State(shared): State<Shared>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    if form.get("code").map(String::as_str) != Some(GOOD_CODE)
        || !form.contains_key("code_verifier")
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "invalid_grant"})),
        )
            .into_response();
    }
    let id_token = test_keys::signed(&answers(&shared).claims);
    Json(json!({
        "access_token": "access",
        "token_type": "Bearer",
        "refresh_token": "apple-refresh",
        "id_token": id_token,
    }))
    .into_response()
}

async fn revoke(
    State(shared): State<Shared>,
    Form(form): Form<HashMap<String, String>>,
) -> StatusCode {
    answers(&shared)
        .revoked
        .push(form.get("token").cloned().unwrap_or_default());
    StatusCode::OK
}

fn providers(base: &str) -> SignInProviders {
    SignInProviders {
        apple: Some(
            Apple::new(
                APPLE_CLIENT.to_string(),
                "TEAM".to_string(),
                "KEY".to_string(),
                &SecretString::from(test_keys::PRIVATE_KEY),
            )
            .expect("the test key")
            .with_endpoints(apple::Endpoints {
                authorize: format!("{base}/apple/authorize"),
                token: format!("{base}/apple/token"),
                keys: format!("{base}/keys"),
                revoke: format!("{base}/apple/revoke"),
            }),
        ),
        google: Some(
            Google::new(GOOGLE_CLIENT.to_string(), SecretString::from("secret")).with_endpoints(
                google::Endpoints {
                    authorize: format!("{base}/google/authorize"),
                    token: format!("{base}/google/token"),
                    keys: format!("{base}/keys"),
                },
            ),
        ),
        github: Some(
            GitHub::new("github-client".to_string(), SecretString::from("secret")).with_endpoints(
                github::Endpoints {
                    authorize: format!("{base}/github/authorize"),
                    token: format!("{base}/github/token"),
                    api: format!("{base}/github/api"),
                },
            ),
        ),
    }
}

fn every_provider() -> ServerSettings {
    ServerSettings {
        accounts_sign_in_apple: true,
        accounts_sign_in_google: true,
        accounts_sign_in_github: true,
        ..ServerSettings::default()
    }
}

/// A router with Alice signed up, every provider enabled, and the fake
/// providers' answers.
async fn router_with(settings: ServerSettings) -> (TestRouter, Shared) {
    let shared = Shared::default();
    let base = fake_providers(shared.clone()).await;
    let router =
        test_router_with_sign_in_providers(TrialUsersMax(2), false, settings, providers(&base))
            .await;
    (router, shared)
}

/// What `start` answered: the provider's URL's state and nonce, and the
/// flow's cookie as a `Cookie` header sends it.
struct Started {
    state: String,
    nonce: String,
    cookie: String,
}

async fn started(router: &Router, path: &str, cookie: Option<&str>) -> Started {
    let (status, headers, _) = request(router, Method::GET, path, cookie, None).await;
    assert_eq!(status, StatusCode::SEE_OTHER, "{path}");
    let location = headers
        .get(header::LOCATION)
        .and_then(|location| location.to_str().ok())
        .expect("sent to the provider");
    let query = query_of(location);
    assert_eq!(
        query.get("code_challenge_method").map(String::as_str),
        Some("S256")
    );
    let set_cookie = set_cookies(&headers)
        .into_iter()
        .find(|cookie| cookie.starts_with("sign_in_provider="))
        .expect("the flow's cookie");
    assert!(set_cookie.contains("SameSite=None"), "{set_cookie}");
    assert!(set_cookie.contains("Secure"), "{set_cookie}");
    assert!(set_cookie.contains("HttpOnly"), "{set_cookie}");
    Started {
        state: query.get("state").cloned().expect("a state"),
        nonce: query.get("nonce").cloned().unwrap_or_default(),
        cookie: set_cookie.split(';').next().expect("its value").to_string(),
    }
}

/// A request with a `Cookie` header and a form, answered with its
/// status, its headers and its body as text.
async fn request(
    router: &Router,
    method: Method,
    path: &str,
    cookie: Option<&str>,
    form: Option<String>,
) -> (StatusCode, HeaderMap, String) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let request = match form {
        Some(form) => request
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(form)),
        None => request.body(Body::empty()),
    }
    .expect("a request");
    let response = router.clone().oneshot(request).await.expect("a response");
    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .into_body()
        .collect()
        .await
        .expect("a body")
        .to_bytes();
    (status, headers, String::from_utf8_lossy(&body).into())
}

fn query_of(url: &str) -> HashMap<String, String> {
    url.split_once('?')
        .map(|(_, query)| query)
        .unwrap_or_default()
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn set_cookies(headers: &HeaderMap) -> Vec<String> {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|cookie| cookie.to_str().ok())
        .map(str::to_string)
        .collect()
}

/// The session cookie the callback set, as a `Cookie` header sends it.
fn session_cookie_of(headers: &HeaderMap) -> Option<String> {
    set_cookies(headers)
        .into_iter()
        .find(|cookie| cookie.starts_with("token=") && !cookie.starts_with("token=;"))
        .map(|cookie| cookie.split(';').next().unwrap_or_default().to_string())
}

/// Where the callback's page moves the browser on to.
fn moved_to(page: &str) -> String {
    let start = page.find("url=").expect("a refresh") + 4;
    let end = page[start..].find('"').expect("its end") + start;
    page[start..end].replace("&amp;", "&")
}

fn id_claims(issuer: &str, audience: &str, subject: &str, email: &str, nonce: &str) -> Value {
    let now = chrono::Utc::now().timestamp();
    json!({
        "iss": issuer,
        "aud": audience,
        "sub": subject,
        "email": email,
        "email_verified": true,
        "name": "Bob Smith",
        "nonce": nonce,
        "iat": now,
        "exp": now + 600,
    })
}

fn google_claims(subject: &str, email: &str, nonce: &str) -> Value {
    id_claims(
        "https://accounts.google.com",
        GOOGLE_CLIENT,
        subject,
        email,
        nonce,
    )
}

/// The callback's GET, with the flow's cookie.
async fn called_back(
    router: &Router,
    provider: &str,
    query: &str,
    cookie: Option<&str>,
) -> (HeaderMap, String) {
    let path = format!("/api/accounts/sign-in/providers/{provider}/callback?{query}");
    let (status, headers, page) = request(router, Method::GET, &path, cookie, None).await;
    assert_eq!(status, StatusCode::OK);
    (headers, moved_to(&page))
}

async fn user_name_of(router: &Router, cookie: &str) -> String {
    let (status, _, user) = send_with(
        router,
        None,
        Some(cookie),
        Method::GET,
        "/api/users/current",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    user["name"].as_str().expect("a name").to_string()
}

#[tokio::test]
async fn accounts_identities_google_signs_up_on_the_web_and_keeps_the_browser_signed_in() {
    let (router, shared) = router_with(every_provider()).await;
    let started = started(
        &router.router,
        "/api/accounts/sign-in/providers/google",
        None,
    )
    .await;
    answers(&shared).claims = google_claims("g-1", "bob@example.com", &started.nonce);
    let (headers, url) = called_back(
        &router.router,
        "google",
        &format!("code={GOOD_CODE}&state={}", started.state),
        Some(&started.cookie),
    )
    .await;
    assert_eq!(url, "/accounts/sign-in?signed_in=1");
    let cookies = set_cookies(&headers);
    assert!(
        cookies
            .iter()
            .any(|cookie| cookie.starts_with("token=") && cookie.contains("Max-Age")),
        "kept logged in: {cookies:?}"
    );
    assert!(
        cookies
            .iter()
            .any(|cookie| cookie.starts_with("sign_in_provider=;")),
        "the flow's cookie removed: {cookies:?}"
    );
    let session = session_cookie_of(&headers).expect("signed in");
    assert_eq!(user_name_of(&router.router, &session).await, "Bob Smith");
}

#[tokio::test]
async fn accounts_identities_refuse_a_callback_this_browser_did_not_start() {
    let (router, shared) = router_with(every_provider()).await;
    let started = started(
        &router.router,
        "/api/accounts/sign-in/providers/google",
        None,
    )
    .await;
    answers(&shared).claims = google_claims("g-1", "bob@example.com", &started.nonce);
    let good = format!("code={GOOD_CODE}&state={}", started.state);
    let (headers, url) = called_back(&router.router, "google", &good, None).await;
    assert_eq!(
        url, "/accounts/sign-in?provider=google&sign_in_error=expired",
        "no cookie"
    );
    assert!(session_cookie_of(&headers).is_none());
    let wrong_state = format!("code={GOOD_CODE}&state=other");
    let (_, url) = called_back(
        &router.router,
        "google",
        &wrong_state,
        Some(&started.cookie),
    )
    .await;
    assert!(url.ends_with("sign_in_error=expired"), "{url}");
    let cancelled = format!("error=access_denied&state={}", started.state);
    let (_, url) = called_back(&router.router, "google", &cancelled, Some(&started.cookie)).await;
    assert!(url.ends_with("sign_in_error=cancelled"), "{url}");
    let bad_code = format!("code=bad&state={}", started.state);
    let (_, url) = called_back(&router.router, "google", &bad_code, Some(&started.cookie)).await;
    assert!(url.ends_with("sign_in_error=failed"), "{url}");
    answers(&shared).claims = google_claims("g-1", "bob@example.com", "another sign-in's");
    let (_, url) = called_back(&router.router, "google", &good, Some(&started.cookie)).await;
    assert!(
        url.ends_with("sign_in_error=failed"),
        "a wrong nonce: {url}"
    );
}

#[tokio::test]
async fn accounts_identities_refuse_an_unverified_email_and_closed_sign_ups() {
    let (router, shared) = router_with(ServerSettings {
        accounts_sign_up: false,
        ..every_provider()
    })
    .await;
    let started = started(
        &router.router,
        "/api/accounts/sign-in/providers/google",
        None,
    )
    .await;
    let good = format!("code={GOOD_CODE}&state={}", started.state);
    answers(&shared).claims = google_claims("g-1", "bob@example.com", &started.nonce);
    let (_, url) = called_back(&router.router, "google", &good, Some(&started.cookie)).await;
    assert!(url.ends_with("sign_in_error=sign_ups_closed"), "{url}");

    let mut unverified = google_claims("g-1", "bob@example.com", &started.nonce);
    unverified["email_verified"] = json!(false);
    answers(&shared).claims = unverified;
    let (_, url) = called_back(&router.router, "google", &good, Some(&started.cookie)).await;
    assert!(url.ends_with("sign_in_error=email_not_verified"), "{url}");

    answers(&shared).claims = google_claims("g-2", "alice@example.com", &started.nonce);
    let (headers, url) = called_back(&router.router, "google", &good, Some(&started.cookie)).await;
    assert_eq!(url, "/accounts/sign-in?signed_in=1", "Alice has an account");
    let session = session_cookie_of(&headers).expect("signed in");
    assert_eq!(user_name_of(&router.router, &session).await, "alice");
}

#[tokio::test]
async fn accounts_identities_a_device_gets_its_code_back_on_the_sign_in_page() {
    let (router, shared) = router_with(every_provider()).await;
    let (verifier, challenge) = app_core::accounts::verifier_and_challenge();
    let started = started(
        &router.router,
        &format!("/api/accounts/sign-in/providers/google?challenge={challenge}&app_port=5555"),
        None,
    )
    .await;
    answers(&shared).claims = google_claims("g-1", "bob@example.com", &started.nonce);
    let (headers, url) = called_back(
        &router.router,
        "google",
        &format!("code={GOOD_CODE}&state={}", started.state),
        Some(&started.cookie),
    )
    .await;
    assert!(
        session_cookie_of(&headers).is_none(),
        "no cookie for a device"
    );
    let query = query_of(&url);
    assert!(url.starts_with("/accounts/sign-in?"), "{url}");
    assert_eq!(query.get("app_port").map(String::as_str), Some("5555"));
    assert_eq!(query.get("challenge"), Some(&challenge));
    let code = query.get("device_code").expect("the device's code");
    let (status, _, session) = send_with(
        &router.router,
        None,
        None,
        Method::POST,
        "/api/accounts/device-token",
        Some(json!({ "code": code, "verifier": verifier })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(session["email"], "bob@example.com");
}

#[tokio::test]
async fn accounts_identities_github_reads_the_api_for_the_verified_email() {
    let (router, shared) = router_with(every_provider()).await;
    answers(&shared).github_emails = json!([
        {"email": "old@example.com", "primary": false, "verified": true},
        {"email": "octo@example.com", "primary": true, "verified": true},
    ]);
    let started = started(
        &router.router,
        "/api/accounts/sign-in/providers/github",
        None,
    )
    .await;
    let (headers, url) = called_back(
        &router.router,
        "github",
        &format!("code={GOOD_CODE}&state={}", started.state),
        Some(&started.cookie),
    )
    .await;
    assert_eq!(url, "/accounts/sign-in?signed_in=1");
    let session = session_cookie_of(&headers).expect("signed in");
    assert_eq!(user_name_of(&router.router, &session).await, "octocat");
}

#[tokio::test]
async fn accounts_identities_apple_posts_back_with_the_name_and_is_revoked_on_delete() {
    let (router, shared) = router_with(every_provider()).await;
    let started = started(
        &router.router,
        "/api/accounts/sign-in/providers/apple",
        None,
    )
    .await;
    let mut claims = id_claims(
        "https://appleid.apple.com",
        APPLE_CLIENT,
        "a-1",
        "abc@privaterelay.appleid.com",
        &started.nonce,
    );
    claims["email_verified"] = json!("true");
    claims.as_object_mut().expect("claims").remove("name");
    answers(&shared).claims = claims;
    let user =
        "%7B%22name%22%3A%7B%22firstName%22%3A%22Ada%22%2C%22lastName%22%3A%22Lovelace%22%7D%7D";
    let form = format!("code={GOOD_CODE}&state={}&user={user}", started.state);
    let (status, headers, page) = request(
        &router.router,
        Method::POST,
        "/api/accounts/sign-in/providers/apple/callback",
        Some(&started.cookie),
        Some(form),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved_to(&page), "/accounts/sign-in?signed_in=1");
    let session = session_cookie_of(&headers).expect("signed in");
    assert_eq!(user_name_of(&router.router, &session).await, "Ada Lovelace");

    app_core::accounts::deletions::create_from_command_line(
        &router.deployment,
        "abc@privaterelay.appleid.com",
    )
    .await
    .expect("deleted");
    assert_eq!(answers(&shared).revoked, vec!["apple-refresh".to_string()]);
}

#[tokio::test]
async fn accounts_identities_a_provider_the_settings_leave_off_is_not_found() {
    let (router, _) = router_with(ServerSettings {
        accounts_sign_in_google: true,
        ..ServerSettings::default()
    })
    .await;
    let (status, _, _) = request(
        &router.router,
        Method::GET,
        "/api/accounts/sign-in/providers/github",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = request(
        &router.router,
        Method::GET,
        "/api/accounts/sign-in/providers/myspace",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn accounts_identities_connect_from_the_account_page() {
    let (router, shared) = router_with(every_provider()).await;
    let alice = format!("token={}", router.token);
    let started = started(
        &router.router,
        "/api/accounts/sign-in/providers/google?connect=true",
        Some(&alice),
    )
    .await;
    answers(&shared).claims = google_claims("g-1", "alice@gmail.example.com", &started.nonce);
    let both = format!("{}; {alice}", started.cookie);
    let (_, url) = called_back(
        &router.router,
        "google",
        &format!("code={GOOD_CODE}&state={}", started.state),
        Some(&both),
    )
    .await;
    assert_eq!(url, "/accounts/current/identities?connected=google");
    let user = app_core::app::users::get_by_token(&router.deployment, &router.token)
        .await
        .expect("alice");
    let connected = identities::list(&router.deployment, &user)
        .await
        .expect("listed");
    assert_eq!(connected.len(), 1);
    assert_eq!(connected[0].email, "alice@gmail.example.com");

    let (status, listed) = super::get(&router, "/api/accounts/current/identities").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed[0]["provider"], "google");
    assert!(listed[0].get("refresh_token").is_none(), "never sent");
    let path = format!("/api/accounts/current/identities/{}", connected[0].id);
    let (status, _) = super::send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = super::send(&router, Method::DELETE, &path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "gone");
    let (_, listed) = super::get(&router, "/api/accounts/current/identities").await;
    assert_eq!(listed, json!([]));
}
