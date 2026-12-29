//! The desktop and mobile app: one window showing the Svelte pages
//! (`../svelte`), and a Tauri command per `app_core` function the pages
//! call, one module per resource at the path of the core module it
//! calls, `app::posts`, each command named resource first, `posts_list`,
//! since the commands are one namespace, see
//! `docs/design/code-organization-axum-tauri-svelte.md`. The app keeps a
//! SQLite file per account signed in on it and one of them active, see
//! `device_accounts`; the other commands read and write the active one
//! as its user, see `user_auth` and `accounts`, and it syncs with the web
//! server, see `sync`. A sign-in happens in the system browser, see
//! `accounts`. On macOS a shortcut anywhere, ⌃⌘T unless changed, opens
//! the Quick Agent's window, a second window, see `quick_picker`. On
//! iOS the bar above the keyboard is hidden, see
//! `keyboard_accessory_bar`.

mod accounts;
mod app;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod clipboard;
mod command_error;
#[cfg(all(debug_assertions, desktop))]
mod dev_directories;
mod device_accounts;
mod feature_flags;
#[cfg(target_os = "ios")]
mod keyboard_accessory_bar;
#[cfg(target_os = "macos")]
mod macos;
mod notifications_settings;
mod public_pages;
mod quick_picker;
mod server_urls;
mod servers;
mod setup_guide;
mod sync;
mod updates;
mod user_auth;
mod version;

use tauri::{Manager, WindowEvent};

pub(crate) const MAIN_WINDOW: &str = "main";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg_attr(not(all(debug_assertions, desktop)), allow(unused_mut))]
    let mut context = tauri::generate_context!();
    #[cfg(all(debug_assertions, desktop))]
    dev_directories::apply(&mut context);
    let builder = tauri::Builder::default();
    #[cfg(target_os = "ios")]
    let builder = builder
        .plugin(tauri_plugin_storekit::init())
        .plugin(tauri_plugin_web_auth_session::init())
        .plugin(tauri_plugin_notifications::init());
    builder
        .plugin(tauri_plugin_opener::init())
        .register_asynchronous_uri_scheme_protocol("files", |context, request, responder| {
            let app = context.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                responder.respond(app::files::content_response(&app, request.uri()).await);
            });
        })
        .setup(|app| {
            #[cfg(target_os = "ios")]
            keyboard_accessory_bar::hide();
            device_accounts::open_and_manage(app)?;
            #[cfg(desktop)]
            app.manage(accounts::sign_in_loopback::AccountsLoopback::default());
            // Before the sync, whose timer reads whether the stream is open
            updates::setup(app);
            sync::setup(app)?;
            accounts::store_transactions::spawn_send_unfinished(app.handle().clone());
            accounts::push_tokens::spawn_send_if_allowed(app.handle().clone());
            quick_picker::register(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == MAIN_WINDOW && came_to_foreground(event) {
                sync::spawn_on_foreground(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            app::current_user::current_user_get,
            app::current_user::current_user_update,
            app::current_community::current_community_get,
            app::current_community::current_community_update,
            app::last_visited_page::last_visited_page_get,
            app::last_visited_page::last_visited_page_update,
            app::avatars::uploads::avatars_uploads_create,
            app::avatars::avatars_update,
            accounts::accounts_sign_in_start,
            accounts::accounts_sign_in_pending,
            accounts::accounts_sign_in_finish,
            accounts::accounts_sign_in_cancel,
            accounts::accounts_sign_out,
            accounts::identities::accounts_identities_list,
            accounts::identities::accounts_identities_delete,
            accounts::password::accounts_password_get,
            accounts::password::accounts_password_update,
            accounts::preferences::accounts_preferences_get,
            accounts::preferences::accounts_preferences_update,
            accounts::push_tokens::accounts_push_tokens_available,
            accounts::push_tokens::accounts_push_tokens_update,
            accounts::deletions::code::accounts_deletions_code_create,
            accounts::deletions::accounts_deletions_create,
            accounts::deletions::accounts_deletions_preview,
            app::communities::communities_list,
            app::communities::communities_get,
            app::communities::communities_create,
            app::communities::communities_update,
            app::communities::communities_settings_update,
            app::communities::communities_delete,
            app::invites::invites_create,
            app::invites::invites_list,
            app::invites::invites_get_by_code,
            app::invites::invites_accept_by_code,
            app::invites::invites_accept,
            app::invites::invites_decline,
            app::join_requests::join_requests_create,
            app::join_requests::join_requests_list,
            app::join_requests::join_requests_cancel,
            app::join_requests::join_requests_list_of_community,
            app::join_requests::join_requests_approve,
            app::join_requests::join_requests_decline,
            app::memberships::memberships_create,
            app::memberships::memberships_list,
            app::memberships::memberships_delete,
            app::memberships::memberships_update,
            public_pages::public_pages_open,
            app::posts::posts_list,
            app::repositories::repositories_list,
            app::projects::projects_list,
            app::projects::projects_get,
            app::projects::projects_create,
            app::projects::projects_merge,
            app::projects::projects_close,
            app::projects_commits::projects_commits_create,
            app::projects_rebases::projects_rebases_create,
            app::projects_git_statuses::projects_git_statuses_get,
            app::github_cli::github_cli_get,
            app::pull_requests::pull_requests_match_repository,
            app::pull_requests::pull_requests_fetch,
            app::pull_requests::pull_requests_fetch_stack,
            app::pull_requests::pull_requests_create_projects,
            app::code_changes::code_changes_list,
            app::code_changes::code_changes_get,
            app::artifacts::artifacts_list,
            app::artifacts::artifacts_get,
            app::artifacts_links::artifacts_links_create,
            app::artifacts_links::artifacts_links_open,
            app::plans::plans_list,
            app::plans::plans_get,
            app::plans::plans_create,
            app::plans_editor_windows::plans_editor_windows_create,
            app::plans_files::plans_files_get,
            app::reviews::reviews_list,
            app::reviews::reviews_list_in_plan,
            app::reviews::reviews_get,
            app::reviews::reviews_submit,
            app::reviews::reviews_close,
            app::reviews_answers::reviews_answers_list,
            app::reviews_answers::reviews_answers_list_in_plan,
            app::reviews_answers::reviews_answers_get,
            app::reviews_messages::reviews_messages_create,
            app::reviews_comments::reviews_comments_create,
            app::reviews_comments::reviews_comments_update,
            app::reviews_comments::reviews_comments_delete,
            app::reviews_comments::reviews_comments_resolve,
            app::agents::agents_list,
            app::agents::agents_create,
            app::agents::agents_terminals_list,
            app::agents::agents_get,
            app::agents::agents_delete,
            app::agents_messages::agents_messages_list,
            app::agents_prompts::agents_prompts_create,
            app::agents_prompt_files::agents_prompt_files_create,
            app::agents_terminal_windows::agents_terminal_windows_create,
            app::agents_terminals::agents_terminals_create,
            app::quick_agent::quick_agent_get,
            app::quick_agent::quick_agent_update,
            app::quick_agent_messages::quick_agent_messages_list,
            app::quick_agent_prompts::quick_agent_prompts_create,
            app::quick_agent_prompt_files::quick_agent_prompt_files_create,
            app::quick_agent_terminal_windows::quick_agent_terminal_windows_create,
            app::quick_agent_terminals::quick_agent_terminals_create,
            app::agents_statuses::agents_statuses_list,
            app::posts::posts_get,
            app::posts::posts_create,
            app::posts::posts_update,
            app::posts::posts_delete,
            app::posts_communities::posts_communities_delete,
            app::communities_feed::communities_feed_get,
            app::communities_feed::communities_feed_unseen_count,
            app::personal_feed::personal_feed_get,
            app::personal_feed::personal_feed_unseen_count,
            app::feeds_viewed::feeds_viewed_update,
            app::posts_reactions::posts_reactions_list,
            app::posts_reactions::posts_reactions_create,
            app::posts_reactions::posts_reactions_delete,
            app::files_reactions::files_reactions_list,
            app::files_reactions::files_reactions_create,
            app::files_reactions::files_reactions_delete,
            app::comments::comments_list,
            app::comments::comments_create,
            app::comments::comments_update,
            app::comments::comments_delete,
            app::files::files_list,
            app::files::duplicates::files_duplicates_list,
            app::files::files_get,
            app::files::files_create,
            app::files::files_update,
            app::files::files_delete,
            app::files::files_cache_get,
            app::files::files_cache_delete,
            app::files::files_copy_supported,
            app::files::files_copy,
            app::files::files_download_supported,
            app::files::files_download,
            sync::sync_run,
            sync::sync_status,
            sync::sync_modes_list,
            sync::sync_set_offline,
            sync::conflicts::conflicts_list,
            sync::conflicts::conflicts_reapply,
            sync::conflicts::conflicts_try_again,
            sync::conflicts::conflicts_delete,
            sync::pending_changes::pending_changes_list,
            device_accounts::device_accounts_list,
            device_accounts::device_accounts_switch,
            device_accounts::device_accounts_switch_next,
            device_accounts::device_accounts_deactivate,
            device_accounts::device_accounts_remove,
            device_accounts::servers::device_servers_create,
            servers::multi_server_get,
            servers::servers_current_get,
            feature_flags::feature_flags_current_list,
            servers::servers_get,
            version::version_get,
            notifications_settings::notifications_settings_open,
            setup_guide::setup_guide_get,
            setup_guide::setup_guide_steps_update,
            app::local_users::local_users_can_create,
            app::local_users::local_users_create,
            app::local_users::local_users_move,
            app::local_users::local_users_keep_separate,
            quick_picker::quick_picker_close,
            quick_picker::quick_picker_open,
            quick_picker::quick_picker_open_app,
            quick_picker::quick_picker_shortcut_get,
            quick_picker::quick_picker_shortcut_update,
            accounts::products::accounts_products_list,
            accounts::products::accounts_products_get,
            accounts::checkouts::accounts_checkouts_create,
            accounts::checkouts::accounts_checkouts_get,
            accounts::purchases::accounts_purchases_list,
            accounts::purchases::accounts_purchases_get,
            accounts::subscriptions::accounts_subscriptions_list,
            accounts::subscriptions::accounts_subscriptions_get,
            accounts::subscriptions::accounts_subscriptions_update,
            accounts::subscriptions::portal::accounts_subscriptions_portal_create,
            accounts::store_transactions::accounts_store_get,
            accounts::store_transactions::accounts_store_transactions_create,
            accounts::store_transactions::accounts_store_transactions_restore,
            accounts::subscriptions::accounts_subscriptions_manage_open
        ])
        .run(context)
        .expect("error while running tauri application");
}

/// The window gained focus, or the app resumed on a phone, which Tauri
/// only reports on mobile builds.
fn came_to_foreground(event: &WindowEvent) -> bool {
    #[cfg(mobile)]
    if matches!(event, WindowEvent::Resumed) {
        return true;
    }
    matches!(event, WindowEvent::Focused(true))
}
