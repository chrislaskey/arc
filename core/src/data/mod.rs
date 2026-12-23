//! Transaction-scoped record access, shared by application workflows.
//! Each context owns its private database adapters; workflows own commits.
//! Bulk lifecycle operations are explicit exceptions to per-resource writes,
//! documented in `docs/design/low-level-contexts.md`.

#[cfg(feature = "app-store")]
pub mod accounts_app_store_notifications;
#[cfg(feature = "stripe")]
pub mod accounts_checkouts;
pub mod accounts_credentials;
pub mod accounts_preferences;
#[cfg(feature = "stripe")]
pub mod accounts_prices;
#[cfg(feature = "stripe")]
pub mod accounts_products;
#[cfg(feature = "stripe")]
pub mod accounts_purchases;
pub mod accounts_push_tokens;
#[cfg(feature = "stripe")]
pub mod accounts_stripe_events;
#[cfg(feature = "stripe")]
pub mod accounts_subscriptions;
pub mod accounts_suspensions;
pub mod accounts_tokens;
pub mod accounts_users;
pub mod accounts_users_identities;
pub mod accounts_users_product_grants;
pub mod accounts_users_roles;
pub mod app_agents;
pub mod app_comments;
pub mod app_communities;
pub mod app_events;
pub mod app_feeds_viewed;
pub mod app_files;
pub mod app_files_communities;
pub mod app_files_reactions;
pub mod app_invites;
pub mod app_jobs;
pub mod app_join_requests;
pub mod app_notifications;
pub mod app_notifications_cursor;
pub mod app_posts;
pub mod app_posts_communities;
pub mod app_posts_reactions;
pub mod app_projects;
pub mod app_purges;
pub mod app_reviews;
pub mod app_reviews_comments;
pub mod app_reviews_messages;
pub(crate) mod app_sync_backfills;
pub(crate) mod app_sync_changes;
pub mod app_sync_state;
pub(crate) mod app_sync_versions;
pub mod app_users;
pub mod app_users_communities;
pub mod device_settings;
pub(crate) mod local_users;
pub(crate) mod trial_users;
