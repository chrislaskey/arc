//! What the server says it is, and the servers it lists.

use super::*;
use app_core::servers::settings::SETTINGS_VERSION_HEADER;

#[tokio::test]
async fn servers_current_get_describes_the_server_to_anyone() {
    let router = test_router().await;
    let (status, _headers, body) = send_with(
        &router.router,
        None,
        None,
        Method::GET,
        "/api/servers/current",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({
            "app_identifier": app_core::app::identity::APP_IDENTIFIER,
            "protocol_version": app_core::sync::PROTOCOL_VERSION,
            "name": "test",
            "display_name": "Test Server",
            "settings_version": ServerSettings::default().version(),
        })
    );
}

#[tokio::test]
async fn servers_settings_get_answers_the_settings_with_their_version_to_anyone() {
    let closed = ServerSettings {
        accounts_sign_up: false,
        ..ServerSettings::default()
    };
    let router = test_router_with(TrialUsersMax(2), false, closed.clone()).await;
    let ask = |path: &'static str| {
        let router = router.router.clone();
        async move { send_with(&router, None, None, Method::GET, path, None).await }
    };
    let (status, _, body) = ask("/api/servers/current/settings").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({
            "settings_version": closed.version(),
            "settings": {
                "accounts_sign_up": false,
                "accounts_sign_in_code": true,
                "accounts_sign_in_apple": false,
                "accounts_sign_in_google": false,
                "accounts_sign_in_github": false,
                "accounts_purchasing": true,
                "support": true,
                "forum": true,
                "communities": "multiple",
                "feature_flags": {},
                "sync_every_seconds_with_updates_stream": 120,
                "sync_every_seconds_without_updates_stream": 30,
            },
        })
    );
    let (_, _, current) = ask("/api/servers/current").await;
    assert_eq!(current["settings_version"], json!(closed.version()));
}

#[tokio::test]
async fn servers_get_answers_only_the_name_and_the_origin_together() {
    let router = test_router().await;
    let ask = |path: &'static str| {
        let router = router.router.clone();
        async move { send_with(&router, None, None, Method::GET, path, None).await }
    };

    let (status, _, body) = ask("/api/servers/acme?url=https%3A%2F%2FAcme.Example.com%2F").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "name": "acme", "url": "https://acme.example.com" })
    );

    let (wrong_origin, _, wrong_origin_body) =
        ask("/api/servers/acme?url=https%3A%2F%2Fevil.example.com").await;
    let (unknown_name, _, unknown_name_body) =
        ask("/api/servers/evil?url=https%3A%2F%2Facme.example.com").await;
    assert_eq!(wrong_origin, StatusCode::NOT_FOUND);
    assert_eq!(unknown_name, StatusCode::NOT_FOUND);
    assert_eq!(
        wrong_origin_body, unknown_name_body,
        "neither half alone tells anything"
    );

    let (no_url, _, _) = ask("/api/servers/acme").await;
    assert_eq!(no_url, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn sync_routes_refuse_another_protocol_version_426_and_send_the_settings_version() {
    let router = test_router().await;
    let pull = |version: Option<&str>| {
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/api/sync/pull")
            .header(header::AUTHORIZATION, format!("Bearer {}", router.token))
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(version) = version {
            request = request.header(app_core::sync::PROTOCOL_VERSION_HEADER, version);
        }
        let request = request.body(Body::from("{}")).expect("a request");
        let router = router.router.clone();
        async move {
            let response = router.oneshot(request).await.expect("a response");
            let version = response
                .headers()
                .get(SETTINGS_VERSION_HEADER)
                .and_then(|value| value.to_str().ok())
                .map(str::to_string);
            (response.status(), version)
        }
    };
    let own = app_core::sync::PROTOCOL_VERSION.to_string();
    let settings_version = ServerSettings::default().version();
    let (status, version) = pull(Some(&own)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        version.as_deref(),
        Some(settings_version.as_str()),
        "every sync answer carries the settings version"
    );
    let (status, version) = pull(None).await;
    assert_eq!(status, StatusCode::UPGRADE_REQUIRED);
    assert_eq!(version.as_deref(), Some(settings_version.as_str()));
    let newer = (app_core::sync::PROTOCOL_VERSION + 1).to_string();
    assert_eq!(pull(Some(&newer)).await.0, StatusCode::UPGRADE_REQUIRED);
}

#[tokio::test]
async fn feature_flags_current_lists_the_flags_on_for_the_user() {
    let settings = ServerSettings {
        feature_flags: app_core::feature_flags::FeatureFlags::from([
            (
                "app_launched".to_string(),
                app_core::feature_flags::FeatureFlag {
                    everyone: true,
                    ..Default::default()
                },
            ),
            (
                "app_piloted".to_string(),
                app_core::feature_flags::FeatureFlag::default(),
            ),
        ]),
        ..ServerSettings::default()
    };
    let router = test_router_with(TrialUsersMax(2), false, settings).await;
    let (status, body) = get(&router, "/api/feature-flags/current").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!(["app_launched"]), "the pilot is no one's yet");
    let (status, _, _) = send_with(
        &router.router,
        None,
        None,
        Method::GET,
        "/api/feature-flags/current",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
