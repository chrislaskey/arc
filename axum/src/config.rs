//! The server's settings, read at start from its `Settings`, see
//! `settings`: where it listens, where the built pages are, whether it is
//! behind a proxy, how many trial users it holds, its address as people
//! reach it, its name for the apps, what it offers them and the other
//! servers it lists;
//! and, one module each, its backend, database, mailer, buckets, Stripe,
//! App Store, pushes and sign-in providers.

pub mod app_store;
pub mod backend;
pub mod database;
pub mod mailer;
pub mod push;
pub mod sign_in_providers;
pub mod storage;
pub mod stripe;

use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;

use app_core::app::identity::APP_NAME;
use app_core::app::server_settings::ServerSettings;
use app_core::servers::{ListedServers, ServerDescription, ServerName};

use crate::settings::Settings;

const DEFAULT_HOST: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
const DEFAULT_PORT: u16 = 4000;
const DEFAULT_SERVER_NAME: &str = "default";

/// The address to listen on: `HOST`, `0.0.0.0` in a container so its
/// proxy reaches the server, else only this machine.
pub fn host(settings: &Settings) -> Result<IpAddr, String> {
    match settings.get("HOST") {
        Some(value) => value
            .parse()
            .map_err(|_| format!("HOST must be an IP address, got '{value}'")),
        None => Ok(DEFAULT_HOST),
    }
}

/// The port to listen on: `PORT`, else 4000.
pub fn port(settings: &Settings) -> Result<u16, String> {
    match settings.get("PORT") {
        Some(value) => value
            .parse()
            .map_err(|_| format!("PORT must be a number, got '{value}'")),
        None => Ok(DEFAULT_PORT),
    }
}

/// The built Svelte pages: `SVELTE_DIST`, else `../svelte/dist` beside this crate.
pub fn svelte_dist(settings: &Settings) -> PathBuf {
    settings
        .get("SVELTE_DIST")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../svelte/dist"))
}

/// The built ops pages: `SVELTE_OPS_DIST`, else `../svelte/dist-ops`
/// beside this crate.
pub fn svelte_ops_dist(settings: &Settings) -> PathBuf {
    settings
        .get("SVELTE_OPS_DIST")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../svelte/dist-ops"))
}

/// Whether the client IP is the reverse proxy's `X-Forwarded-For`
/// header, `TRUST_PROXY_HEADERS=1`; off unless the proxy is the only way
/// in, see `rate_limits`.
pub fn trust_proxy_headers(settings: &Settings) -> bool {
    matches!(
        settings.get("TRUST_PROXY_HEADERS").as_deref(),
        Some("1") | Some("true") | Some("yes")
    )
}

/// How many trial users the server holds at once, `TRIAL_USERS_MAX`; 0,
/// the default, turns trials off, see `app_core::accounts::trial_users`.
#[derive(Clone, Copy)]
pub struct TrialUsersMax(pub i64);

impl TrialUsersMax {
    /// `TRIAL_USERS_MAX`; unset, 0.
    pub fn open(settings: &Settings) -> Result<TrialUsersMax, String> {
        match settings.get("TRIAL_USERS_MAX") {
            Some(max) => max
                .parse()
                .map(TrialUsersMax)
                .map_err(|_| format!("TRIAL_USERS_MAX must be a number, not '{max}'")),
            None => Ok(TrialUsersMax(0)),
        }
    }
}

/// The server's address as people reach it, with no trailing slash,
/// `SERVER_URL`, `http://localhost:4000` when unset. Stripe's return
/// links start with it.
#[derive(Clone)]
pub struct ServerUrl(pub String);

impl ServerUrl {
    pub fn open(settings: &Settings) -> Result<ServerUrl, String> {
        let url = settings
            .get("SERVER_URL")
            .unwrap_or_else(|| "http://localhost:4000".to_string());
        let url = url.trim().trim_end_matches('/').to_string();
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err(format!(
                "SERVER_URL must start with http:// or https://, got '{url}'"
            ));
        }
        Ok(ServerUrl(url))
    }
}

/// What this server says it is, see `app_core::servers`: `SERVER_NAME`,
/// a slug, `default` when unset, and `SERVER_DISPLAY_NAME`, the app's
/// name when unset, with its settings' version.
pub fn server_description(
    settings: &Settings,
    server_settings: &ServerSettings,
) -> Result<ServerDescription, String> {
    let name = settings
        .get("SERVER_NAME")
        .unwrap_or_else(|| DEFAULT_SERVER_NAME.to_string());
    let name = ServerName::parse(name.trim()).map_err(|error| format!("SERVER_NAME: {error}"))?;
    let display_name = settings
        .get("SERVER_DISPLAY_NAME")
        .map(|display_name| display_name.trim().to_string())
        .filter(|display_name| !display_name.is_empty())
        .unwrap_or_else(|| APP_NAME.to_string());
    Ok(ServerDescription::current(
        name,
        &display_name,
        server_settings,
    ))
}

/// What this server offers, see `app_core::servers::settings`:
/// `SERVER_SETTINGS`, a JSON document of known keys,
/// `{"accounts_sign_up": false}`; the defaults when
/// unset. An unknown key or a wrong type stops the server at start.
pub fn server_settings(settings: &Settings) -> Result<ServerSettings, String> {
    let json = settings.get("SERVER_SETTINGS").unwrap_or_default();
    ServerSettings::parse_strict(&json).map_err(|error| format!("SERVER_SETTINGS: {error}"))
}

/// The other servers this one lists, `LISTED_SERVERS`, entries of a name
/// and an origin, `acme=https://acme.example,beta=https://beta.example`;
/// none when unset. A malformed entry stops the server at start.
pub fn listed_servers(settings: &Settings) -> Result<ListedServers, String> {
    let entries = settings.get("LISTED_SERVERS").unwrap_or_default();
    ListedServers::parse(&entries).map_err(|error| format!("LISTED_SERVERS: {error}"))
}
