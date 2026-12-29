//! Every route: the JSON API under `/api`, grouped by app as core is,
//! with the ops app's under `/api/ops`, see `ops`, what the server says
//! it is under `/api/servers`, see `servers`, the public website's
//! pages, see `public_pages`, the ops app's pages, then the Svelte pages.
//! A path none of them and the built files don't know gets `index.html`,
//! so the pages' router (`svelte/src/lib/router.js`) shows the page at
//! that path, and every page is reloadable and linkable.

use std::path::Path;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{Method, StatusCode, Uri};
use axum::middleware;
use axum::routing::{any, delete, get, post, put};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::accounts::{
    app_store_notifications, checkouts, deletions, identities, password, preferences, products,
    purchases, push_tokens, store_transactions, stripe_events, subscriptions, trial_users,
    unsubscribes,
};
use crate::api_error::ApiError;
use crate::app::{
    agents, agents_messages, agents_prompt_files, agents_prompts, agents_statuses,
    agents_terminal_windows, agents_terminals, artifacts, artifacts_links, avatars, code_changes,
    comments, communities, communities_feed, current_community, current_user, feeds_viewed, files,
    files_reactions, github_cli, invites, join_requests, memberships, personal_feed, plans,
    plans_editor_windows, plans_files, posts, posts_communities, posts_reactions, projects,
    projects_commits, projects_git_statuses, projects_rebases, pull_requests, quick_agent,
    quick_agent_messages, quick_agent_prompt_files, quick_agent_prompts,
    quick_agent_terminal_windows, quick_agent_terminals, repositories, reviews, reviews_answers,
    reviews_comments, reviews_messages,
};
use crate::state::AppState;
use crate::sync;
use crate::updates;
use crate::{
    accounts, feature_flags, ops, public_pages, rate_limits, servers, setup_guide, version,
};

pub fn router(svelte_dist: &Path, ops_dist: &Path, state: AppState) -> Router {
    let pages = ServeDir::new(svelte_dist).fallback(ServeFile::new(svelte_dist.join("index.html")));
    Router::new()
        .merge(app_api())
        .merge(sync_api(&state))
        .merge(accounts_api(&state))
        .route("/api/version", get(version::get))
        .route("/api/setup-guide", get(setup_guide::get))
        .merge(servers_api(&state))
        .merge(ops::api(state.clone()))
        .route("/api", any(api_not_found))
        .route("/api/{*path}", any(api_not_found))
        .with_state(state.clone())
        .merge(public_pages::router(svelte_dist))
        .merge(ops::pages(ops_dist, state.clone()))
        .fallback_service(pages)
        .layer(TraceLayer::new_for_http())
}

/// The app's API, `app`.
fn app_api() -> Router<AppState> {
    Router::new()
        .route(
            "/api/users/current",
            get(current_user::get).put(current_user::update),
        )
        .route(
            "/api/communities/current",
            get(current_community::get).put(current_community::update),
        )
        .route(
            "/api/feature-flags/current",
            get(feature_flags::list_current),
        )
        .route("/api/users/current/feed", get(personal_feed::get))
        .route(
            "/api/users/current/feed/unseen",
            get(personal_feed::unseen_count),
        )
        .route(
            "/api/users/current/feed/viewed",
            put(feeds_viewed::personal_update),
        )
        .route("/api/users/current/updates", get(updates::get))
        .route("/api/users/current/avatar", put(avatars::update))
        .route(
            "/api/users/current/avatar/uploads",
            post(avatars::uploads::create),
        )
        .route("/api/posts", get(posts::list).post(posts::create))
        .route("/api/repositories", get(repositories::list))
        .route("/api/projects", get(projects::list).post(projects::create))
        .route("/api/projects/{id}", get(projects::get))
        .route(
            "/api/pull_requests/repository",
            get(pull_requests::match_repository),
        )
        .route("/api/pull_requests/fetch", post(pull_requests::fetch))
        .route("/api/github_cli", get(github_cli::get))
        .route(
            "/api/pull_requests/stack/fetch",
            post(pull_requests::fetch_stack),
        )
        .route(
            "/api/pull_requests/projects",
            post(pull_requests::create_projects),
        )
        .route("/api/projects/{id}/code_changes", get(code_changes::list))
        .route(
            "/api/projects/{id}/code_changes/file",
            get(code_changes::get),
        )
        .route(
            "/api/projects/{id}/git_status",
            get(projects_git_statuses::get),
        )
        .route("/api/projects/{id}/commits", post(projects_commits::create))
        .route("/api/projects/{id}/rebases", post(projects_rebases::create))
        .route("/api/projects/{id}/reviews", get(reviews::list))
        .route("/api/reviews/{id}", get(reviews::get))
        .route("/api/reviews/{id}/submit", post(reviews::submit))
        .route("/api/reviews/{id}/close", post(reviews::close))
        .route("/api/reviews/{id}/answers", get(reviews_answers::get))
        .route("/api/reviews/{id}/messages", post(reviews_messages::create))
        .route(
            "/api/projects/{id}/reviews_answers",
            get(reviews_answers::list),
        )
        .route(
            "/api/projects/{id}/reviews_comments",
            post(reviews_comments::create),
        )
        .route(
            "/api/reviews_comments/{id}",
            get(reviews_comments::get)
                .put(reviews_comments::update)
                .delete(reviews_comments::delete),
        )
        .route(
            "/api/reviews_comments/{id}/resolved",
            put(reviews_comments::resolve),
        )
        .route("/api/projects/{id}/artifacts", get(artifacts::list))
        .route(
            "/api/projects/{id}/plans",
            get(plans::list).post(plans::create),
        )
        .route("/api/projects/{id}/plans/{plan}", get(plans::get))
        .route(
            "/api/projects/{id}/plans/{plan}/reviews",
            get(reviews::list_in_plan),
        )
        .route(
            "/api/projects/{id}/plans/{plan}/reviews_answers",
            get(reviews_answers::list_in_plan),
        )
        .route(
            "/api/projects/{id}/plans/{plan}/editor_windows",
            post(plans_editor_windows::create),
        )
        .route(
            "/api/projects/{id}/plans/{plan}/files/{*path}",
            get(plans_files::get),
        )
        .route("/api/projects/{id}/artifacts/{*path}", get(artifacts::get))
        .route(
            "/api/projects/{id}/artifacts_links",
            post(artifacts_links::create),
        )
        .route(
            "/api/artifacts_links/{token}/{*path}",
            get(artifacts_links::file),
        )
        .route("/api/projects/{id}/merge", post(projects::merge))
        .route("/api/projects/{id}/close", post(projects::close))
        .route("/api/agents/terminals", get(agents::terminals_list))
        .route("/api/agents/{id}", get(agents::get).delete(agents::delete))
        .route("/api/agents/{id}/messages", get(agents_messages::list))
        .route("/api/agents/{id}/prompts", post(agents_prompts::create))
        .route(
            "/api/agents/{id}/prompt_files",
            post(agents_prompt_files::create).layer(DefaultBodyLimit::max(
                app_core::app::agents_prompt_files::MAX_REQUEST_BYTES,
            )),
        )
        .route(
            "/api/agents/{id}/terminal_window",
            post(agents_terminal_windows::create),
        )
        .route("/api/agents/{id}/terminal", post(agents_terminals::create))
        .route(
            "/api/quick_agent",
            get(quick_agent::get).put(quick_agent::update),
        )
        .route("/api/quick_agent/messages", get(quick_agent_messages::list))
        .route(
            "/api/quick_agent/prompts",
            post(quick_agent_prompts::create),
        )
        .route(
            "/api/quick_agent/prompt_files",
            post(quick_agent_prompt_files::create).layer(DefaultBodyLimit::max(
                app_core::app::agents_prompt_files::MAX_REQUEST_BYTES,
            )),
        )
        .route(
            "/api/quick_agent/terminal",
            post(quick_agent_terminals::create),
        )
        .route(
            "/api/quick_agent/terminal_window",
            post(quick_agent_terminal_windows::create),
        )
        .route(
            "/api/projects/{id}/agents",
            get(agents::list).post(agents::create),
        )
        .route(
            "/api/projects/{id}/agents/statuses",
            get(agents_statuses::list),
        )
        .route(
            "/api/posts/{id}",
            get(posts::get).put(posts::update).delete(posts::delete),
        )
        .route(
            "/api/posts/{post_id}/communities/{community_id}",
            delete(posts_communities::delete),
        )
        .route(
            "/api/posts/{post_id}/reactions",
            get(posts_reactions::list).post(posts_reactions::create),
        )
        .route(
            "/api/posts/{post_id}/reactions/{id}",
            delete(posts_reactions::delete),
        )
        .route(
            "/api/posts/{post_id}/comments",
            get(comments::list).post(comments::create),
        )
        .route(
            "/api/comments/{id}",
            get(comments::get)
                .put(comments::update)
                .delete(comments::delete),
        )
        .route("/api/files", get(files::list).post(files::create))
        .route("/api/files/uploads", post(files::uploads::create))
        // A read, but a POST: hundreds of checksums do not fit a URL.
        .route("/api/files/duplicates", post(files::duplicates::list))
        .route(
            "/api/files/{id}",
            get(files::get).put(files::update).delete(files::delete),
        )
        .route("/api/files/{id}/content", get(files::content))
        .route(
            "/api/files/{file_id}/reactions",
            get(files_reactions::list).post(files_reactions::create),
        )
        .route(
            "/api/files/{file_id}/reactions/{id}",
            delete(files_reactions::delete),
        )
        .route(
            "/api/communities",
            get(communities::list).post(communities::create),
        )
        .route(
            "/api/communities/{id}",
            get(communities::get)
                .put(communities::update)
                .delete(communities::delete),
        )
        .route(
            "/api/communities/{community_id}/feed",
            get(communities_feed::get),
        )
        .route(
            "/api/communities/{community_id}/feed/unseen",
            get(communities_feed::unseen_count),
        )
        .route(
            "/api/communities/{community_id}/feed/viewed",
            put(feeds_viewed::community_update),
        )
        .route(
            "/api/communities/{id}/settings",
            put(communities::settings_update),
        )
        .route(
            "/api/communities/{community_id}/membership",
            post(memberships::create).delete(memberships::delete),
        )
        .route(
            "/api/communities/{community_id}/memberships",
            get(memberships::list),
        )
        .route("/api/memberships/{id}", put(memberships::update))
        .route(
            "/api/communities/{community_id}/invites",
            post(invites::create),
        )
        .route("/api/invites", get(invites::list))
        .route("/api/invites/{id}", delete(invites::decline))
        .route("/api/invites/{id}/accept", post(invites::accept))
        .route("/api/invites/codes/{code}", get(invites::get_by_code))
        .route(
            "/api/invites/codes/{code}/accept",
            post(invites::accept_by_code),
        )
        .route(
            "/api/communities/{community_id}/join-requests",
            get(join_requests::list_of_community).post(join_requests::create),
        )
        .route("/api/join-requests", get(join_requests::list))
        .route("/api/join-requests/{id}", delete(join_requests::cancel))
        .route(
            "/api/join-requests/{id}/approve",
            post(join_requests::approve),
        )
        .route(
            "/api/join-requests/{id}/decline",
            post(join_requests::decline),
        )
}

/// The sync API, `sync`, for the devices: every route requires the
/// device's protocol version to be this server's, and every answer
/// carries this server's settings version.
fn sync_api(state: &AppState) -> Router<AppState> {
    Router::new()
        .route(
            "/api/sync/push",
            post(sync::push).layer(DefaultBodyLimit::max(app_core::sync::MAX_PUSH_BYTES)),
        )
        .route("/api/sync/pull", post(sync::pull))
        .route(
            "/api/sync/bytes/{table}/uploads",
            post(sync::bytes::uploads::create),
        )
        .route(
            "/api/sync/bytes/{table}/{id}/content",
            get(sync::bytes::content),
        )
        .route("/api/sync/backfill", post(sync::backfill))
        .route_layer(middleware::from_fn(sync::protocol_version_required))
        .layer(middleware::from_fn_with_state(
            state.server_settings.clone(),
            sync::settings_version_sent,
        ))
}

/// What this server says it is, and the servers it lists, rate limited
/// per client IP so names cannot be guessed quickly, see `servers`.
fn servers_api(state: &AppState) -> Router<AppState> {
    let listed = Router::new()
        .route("/api/servers/{name}", get(servers::get))
        .layer(rate_limits::per_ip_layer(state.trust_proxy_headers));
    Router::new()
        .route("/api/servers/current", get(servers::current::get))
        .route("/api/servers/current/settings", get(servers::settings::get))
        .merge(listed)
}

/// The accounts app's API, `accounts`: signing in and out, rate limited
/// per client IP, then the account and what it buys, refused when the
/// server's settings turn purchasing off.
fn accounts_api(state: &AppState) -> Router<AppState> {
    let sign_in = Router::new()
        .route("/api/accounts/sign-in", post(accounts::sign_in))
        .route("/api/accounts/code", post(accounts::code))
        .route("/api/accounts/code/resend", post(accounts::code_resend))
        .route(
            "/api/accounts/sign-in/confirm",
            post(accounts::sign_in_confirm),
        )
        .route(
            "/api/accounts/sign-in/password",
            post(accounts::sign_in_password),
        )
        .route(
            "/api/accounts/sign-in/providers/{provider}",
            get(identities::start),
        )
        .route(
            "/api/accounts/sign-in/providers/{provider}/callback",
            get(identities::callback).post(identities::callback_form),
        )
        .route("/api/accounts/current/identities", get(identities::list))
        .route(
            "/api/accounts/current/identities/{id}",
            delete(identities::delete),
        )
        .route(
            "/api/accounts/current/password",
            get(password::get).put(password::update),
        )
        .route(
            "/api/accounts/current/preferences",
            get(preferences::get).put(preferences::update),
        )
        .route("/api/accounts/current/push-token", put(push_tokens::update))
        .route("/api/accounts/device-token", post(accounts::device_token))
        .route("/api/accounts/sign-out", delete(accounts::sign_out))
        .route(
            "/api/accounts/deletions/code",
            post(deletions::code::create),
        )
        .route("/api/accounts/deletions", post(deletions::create))
        .route("/api/accounts/deletions/preview", get(deletions::preview))
        .route(
            "/api/accounts/trial",
            get(trial_users::get).post(trial_users::create),
        )
        .route("/api/accounts/unsubscribes", post(unsubscribes::create))
        .layer(rate_limits::per_ip_layer(state.trust_proxy_headers));
    let purchasing = Router::new()
        .route("/api/accounts/webhooks/stripe", post(stripe_events::create))
        .route(
            "/api/accounts/webhooks/app-store",
            post(app_store_notifications::create),
        )
        .route(
            "/api/accounts/store-transactions",
            post(store_transactions::create),
        )
        .route("/api/accounts/products", get(products::list))
        .route("/api/accounts/products/{id}", get(products::get))
        .route("/api/accounts/checkouts", post(checkouts::create))
        .route("/api/accounts/checkouts/{id}", get(checkouts::get))
        .route("/api/accounts/purchases", get(purchases::list))
        .route("/api/accounts/purchases/{id}", get(purchases::get))
        .route("/api/accounts/subscriptions", get(subscriptions::list))
        .route(
            "/api/accounts/subscriptions/{id}",
            get(subscriptions::get).put(subscriptions::update),
        )
        .route(
            "/api/accounts/subscriptions/{id}/portal",
            post(subscriptions::portal::create),
        )
        .route_layer(middleware::from_fn_with_state(
            state.server_settings.clone(),
            accounts::purchasing_enabled,
        ));
    Router::new().merge(sign_in).merge(purchasing)
}

/// An API path no route has: a JSON 404, so a page asking a server that
/// lacks the route sees an error and not the pages' HTML.
pub(crate) async fn api_not_found(method: Method, uri: Uri) -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        format!("The server has no API route {method} {}", uri.path()),
    )
}
