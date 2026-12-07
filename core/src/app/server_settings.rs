//! The keys of a server's settings, see `servers::settings` for how
//! they are read and versioned. Most turn on code the app already has,
//! one field each, named for the app whose code it turns on
//! (`accounts_sign_up`). Each key has the value a server has when its
//! settings leave it out. A key never changes type; a new meaning is a
//! new key. Every app edits this list to add its own.

use serde::{Deserialize, Serialize};

use crate::feature_flags::FeatureFlags;

/// A server's settings, each key with the value it has when left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerSettings {
    /// Whether the server takes new sign-ups, trial users included.
    pub accounts_sign_up: bool,
    /// Whether a person may sign in with an emailed code; off, by
    /// password alone, and the server sends no sign-in emails.
    pub accounts_sign_in_code: bool,
    /// Whether a person may log in with Apple; on, the server needs its
    /// `SIGN_IN_APPLE_*` credentials, see
    /// `docs/design/accounts-sign-in-providers.md`.
    pub accounts_sign_in_apple: bool,
    /// Whether a person may log in with Google, with its
    /// `SIGN_IN_GOOGLE_*` credentials.
    pub accounts_sign_in_google: bool,
    /// Whether a person may log in with GitHub, with its
    /// `SIGN_IN_GITHUB_*` credentials.
    pub accounts_sign_in_github: bool,
    /// Whether the server sells plans and products; off, it answers
    /// none of the purchasing routes and the pages offer nothing to buy.
    pub accounts_purchasing: bool,
    /// Whether the support app is enabled; disabled, the pages show
    /// neither its tab nor its pages.
    pub support: bool,
    /// Whether the forum app is enabled; disabled, the pages show
    /// neither its tab nor its pages.
    pub forum: bool,
    /// How many communities the pages show a person.
    pub communities: Communities,
    /// New code on for some people first, see `feature_flags`.
    pub feature_flags: FeatureFlags,
    /// How often the app syncs while it holds its stream of updates,
    /// which tells it of the person's own changes at once.
    pub sync_every_seconds_with_updates_stream: u64,
    /// How often the app syncs while it holds no stream of updates.
    pub sync_every_seconds_without_updates_stream: u64,
}

impl Default for ServerSettings {
    fn default() -> ServerSettings {
        ServerSettings {
            accounts_sign_up: true,
            accounts_sign_in_code: true,
            accounts_sign_in_apple: false,
            accounts_sign_in_google: false,
            accounts_sign_in_github: false,
            accounts_purchasing: true,
            support: true,
            forum: true,
            communities: Communities::Multiple,
            feature_flags: FeatureFlags::new(),
            sync_every_seconds_with_updates_stream: 120,
            sync_every_seconds_without_updates_stream: 30,
        }
    }
}

/// How many communities the pages show a person: `Multiple`, every
/// community, the switcher and the communities pages; `Single`, only
/// the one they work in, with none of those, for an app that is not
/// many groups' at once. The communities are made the same either way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Communities {
    #[default]
    Multiple,
    Single,
}
