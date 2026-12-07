//! The web server: `app_core` over a JSON API under `/api`, the sync
//! endpoints the apps converge with under `/api/sync`, the public website's
//! pages, see `public_pages`, and the Svelte pages (`../svelte/dist`) at
//! every other path. Every request is from a user, see `user_auth`.
//!
//! `ServerConfig::from_settings` reads every setting at start, from a file
//! or the environment, see `settings` and `config`. The server listens on
//! `HOST`, 127.0.0.1 when unset, and `PORT`, 4000 when unset,
//! and opens the database `DATABASE_URL` names: a SQLite file, under `data/`
//! beside this crate when unset, or a PostgreSQL database. With
//! `BACKEND=remote` it opens none, and a remote backend owns the data,
//! see `config::backend`. The email it
//! sends goes where `MAILER` says, see `config::mailer`, pictures go to the bucket
//! `STORAGE_BUCKET` names and files' bytes to `STORAGE_PRIVATE_BUCKET`'s,
//! see `config::storage`, and its accounts routes are rate limited, see
//! `rate_limits`. It sells through Stripe with `STRIPE_SECRET_KEY` and
//! `STRIPE_TAX`, see `config::stripe`, whose webhook needs
//! `STRIPE_WEBHOOK_SECRET`, and whose return links start with
//! `SERVER_URL`. It tells the apps what it is, `SERVER_NAME` and
//! `SERVER_DISPLAY_NAME`, and which other servers it lists,
//! `LISTED_SERVERS`, see `servers`.
//!
//! `start` runs the server until `RunningServer::shutdown`. It runs the
//! recurring jobs as they come due, see `jobs`, and the app's tasks while
//! it is up, see `server_tasks`. `run_command` runs a command on the
//! database instead, see `command_line`.
//!
//! The routes mirror core: a handler sits at the path of the core module
//! it calls, `app::posts` for `app_core::app::posts`, see
//! `docs/design/code-organization-axum-tauri-svelte.md`.

mod accounts;
mod api_error;
mod app;
mod command_line;
mod config;
mod feature_flags;
mod jobs;
mod ops;
mod public_pages;
mod rate_limits;
mod request_locale;
mod router;
mod server_tasks;
mod servers;
pub mod settings;
mod setup_guide;
mod state;
mod sync;
#[cfg(test)]
mod tests;
mod updates;
mod user_auth;
mod version;

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::oneshot;
use tokio::task::{JoinHandle, JoinSet};

use app_core::app::server_settings::ServerSettings;
use app_core::database::Database;
use app_core::deployment::{Deployment, FileStore, Mailing};
use app_core::servers::settings::SettingsDocument;
use app_core::servers::{ListedServers, ServerDescription};
use app_core::services::app_store::AppStore;
use app_core::services::mailer::Mailer;
use app_core::services::push::PushSender;
use app_core::services::sign_in_providers::SignInProviders;
use app_core::services::storage::Storage;
use app_core::services::stripe::Stripe;
use app_core::updates::Updates;

use crate::config::backend::Backend;
use crate::config::stripe::StripeSigningSecret;
use crate::config::{ServerUrl, TrialUsersMax};
use crate::rate_limits::RateLimits;
use crate::settings::Settings;
use crate::state::AppState;

/// Everything the server is started with, read by `from_settings`. A
/// value only the caller knows, such as a path, is set on the `Settings`
/// first, see `Settings::set`.
pub struct ServerConfig {
    host: IpAddr,
    port: u16,
    backend: Backend,
    svelte_dist: PathBuf,
    svelte_ops_dist: PathBuf,
    server_url: ServerUrl,
    server_settings: ServerSettings,
    server_description: ServerDescription,
    listed_servers: ListedServers,
    trial_users_max: TrialUsersMax,
    trust_proxy_headers: bool,
    mailer: Mailer,
    public_bucket: Option<Storage>,
    private_bucket: Option<Storage>,
    stripe: Option<Stripe>,
    stripe_signing_secret: StripeSigningSecret,
    app_store: Option<AppStore>,
    push: Option<PushSender>,
    sign_in_providers: SignInProviders,
}

impl ServerConfig {
    /// Reads every setting, stopping at the first that is wrong.
    pub fn from_settings(settings: &Settings) -> Result<ServerConfig, String> {
        let backend = Backend::from_settings(settings)?;
        let mailer = config::mailer::open(settings)?;
        let server_url = ServerUrl::open(settings)?;
        let public_bucket = config::storage::open_public(settings)?;
        let private_bucket = config::storage::open_private(settings)?;
        let stripe = config::stripe::open(settings)?;
        let app_store = config::app_store::open(settings)?;
        let push = config::push::open(settings)?;
        let server_settings = config::server_settings(settings)?;
        let sign_in_providers = config::sign_in_providers::open(settings, &server_settings)?;
        Ok(ServerConfig {
            host: config::host(settings)?,
            port: config::port(settings)?,
            backend,
            svelte_dist: config::svelte_dist(settings),
            svelte_ops_dist: config::svelte_ops_dist(settings),
            server_url,
            server_description: config::server_description(settings, &server_settings)?,
            server_settings,
            listed_servers: config::listed_servers(settings)?,
            trial_users_max: TrialUsersMax::open(settings)?,
            trust_proxy_headers: config::trust_proxy_headers(settings),
            mailer,
            public_bucket,
            private_bucket,
            stripe,
            stripe_signing_secret: config::stripe::open_signing_secret(settings),
            app_store,
            push,
            sign_in_providers,
        })
    }
}

/// A server `start` started, until `shutdown`.
pub struct RunningServer {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    served: JoinHandle<std::io::Result<()>>,
    background: JoinSet<()>,
    database: Database,
}

impl RunningServer {
    /// Where it listens, with the port the system gave when the config
    /// asked for 0.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Stops taking connections, waits up to `timeout` for the open
    /// requests, stops the jobs and the server's tasks, then closes the
    /// database. A request still open then, such as a long poll, is left
    /// to end with the process. A job stopped in a transaction rolls it
    /// back, and runs again when it is next due.
    pub async fn shutdown(mut self, timeout: Duration) {
        let _ = self.stop.send(());
        let mut served = self.served;
        match tokio::time::timeout(timeout, &mut served).await {
            Ok(Ok(Ok(()))) => tracing::info!("stopped"),
            Ok(Ok(Err(error))) => tracing::warn!("server stopped: {error}"),
            Ok(Err(error)) => tracing::warn!("server stopped: {error}"),
            Err(_) => {
                tracing::warn!("requests still open after {timeout:?}, stopping anyway");
                served.abort();
            }
        }
        self.background.shutdown().await;
        if tokio::time::timeout(timeout, self.database.close())
            .await
            .is_err()
        {
            tracing::warn!("database still in use after {timeout:?}");
        }
    }
}

/// Opens the database, starts the jobs and the server's tasks, and serves
/// the routes on the config's address until `RunningServer::shutdown`.
pub async fn start(config: ServerConfig) -> Result<RunningServer, String> {
    let deployment = open_deployment(&config).await?;
    let address = SocketAddr::new(config.host, config.port);
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|error| format!("could not listen on {address}: {error}"))?;
    let address = listener
        .local_addr()
        .map_err(|error| format!("could not listen on {address}: {error}"))?;
    tracing::info!("listening on http://{address}");

    let mut background = JoinSet::new();
    let rate_limits = RateLimits::new();
    let forgetting = rate_limits.clone();
    background.spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60 * 60)).await;
            forgetting.forget_old();
        }
    });
    jobs::spawn(&mut background, deployment.clone());
    let server_state = Arc::default();
    let updates = Updates::default();
    server_tasks::spawn(
        &mut background,
        deployment.clone(),
        Arc::clone(&server_state),
        updates.clone(),
    );
    let database = deployment.database.clone();
    let state = AppState {
        deployment,
        mailer: config.mailer,
        rate_limits,
        trust_proxy_headers: config.trust_proxy_headers,
        trial_users_max: config.trial_users_max,
        stripe_signing_secret: config.stripe_signing_secret,
        stripe: config.stripe,
        server_url: config.server_url,
        server_description: config.server_description,
        server_settings: Arc::new(SettingsDocument::of(config.server_settings)),
        listed_servers: Arc::new(config.listed_servers),
        updates,
        server_state,
    };

    let app = router::router(&config.svelte_dist, &config.svelte_ops_dist, state);
    let (stop, stopped) = oneshot::channel::<()>();
    let served = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async {
            let _ = stopped.await;
        })
        .await
    });
    Ok(RunningServer {
        address,
        stop,
        served,
        background,
        database,
    })
}

/// Runs the command `arguments` names, such as `jobs run`, on the
/// config's database, then closes it.
pub async fn run_command(config: ServerConfig, arguments: &[String]) -> Result<(), String> {
    if matches!(config.backend, Backend::Remote(_)) {
        return Err("with BACKEND=remote, run commands on the backend".to_string());
    }
    let deployment = open_deployment(&config).await?;
    let result = command_line::run(&deployment, config.stripe.as_ref(), arguments).await;
    deployment.database.close().await;
    result
}

/// The config's backend, opened, with its mailer, buckets, Stripe, App
/// Store and pushes.
async fn open_deployment(config: &ServerConfig) -> Result<Deployment, String> {
    let deployment = config.backend.open().await?.with_mailing(Mailing {
        mailer: config.mailer.clone(),
        server_url: config.server_url.0.trim_end_matches('/').to_string(),
    });
    let deployment = match &config.public_bucket {
        Some(public) => deployment.with_avatar_bucket(public.clone()),
        None => deployment,
    };
    let deployment = match &config.private_bucket {
        Some(private) => deployment.with_file_store(FileStore::Bucket(private.clone())),
        None => deployment,
    };
    let deployment = match &config.stripe {
        Some(stripe) => deployment.with_stripe(stripe.clone()),
        None => deployment,
    };
    let deployment = match &config.app_store {
        Some(app_store) => deployment.with_app_store(app_store.clone()),
        None => deployment,
    };
    let deployment = match &config.push {
        Some(push) => deployment.with_push(push.clone()),
        None => deployment,
    };
    Ok(deployment.with_sign_in_providers(config.sign_in_providers.clone()))
}
