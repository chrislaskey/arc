//! Clients for the services the application talks to. Each is an enum
//! of the real client and a memory one that tests and development use.
//! An app lists its own here beside the template's.

pub mod agents;
#[cfg(feature = "app-store")]
pub mod app_store;
#[cfg(feature = "remote-backend")]
pub mod backend;
pub mod git_diffs;
pub mod git_remotes;
pub mod git_statuses;
pub mod git_worktrees;
pub mod github_cli;
pub mod login_shells;
pub mod mailer;
pub mod processes;
pub mod push;
pub mod rex;
#[cfg(feature = "sign-in-providers")]
pub mod sign_in_providers;
#[cfg(feature = "object-storage")]
pub mod storage;
#[cfg(feature = "stripe")]
pub mod stripe;
pub mod terminal_app;
pub mod tmux;
pub mod web_server;
