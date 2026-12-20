//! The keys of a community's settings: what its admins choose for it,
//! kept on its row and synced with it, see "Community settings" in
//! `docs/design/permissions.md`. Each key has the value a community has
//! when its settings leave it out. A key never changes type; a new
//! meaning is a new key. Every app edits this list to add its own, and
//! checks one where it applies, beside the permissions,
//! `community.settings.members_invite && ...`.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A community's settings, each key with the value it has when left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommunitySettings {
    /// The emojis members react with; none for every emoji. See
    /// `docs/design/reactions.md`.
    pub reactions_emojis: Option<Vec<String>>,
    /// The community's files members react with.
    pub reactions_file_ids: Vec<Uuid>,
    /// The directories New project's repositories are found in, each a
    /// repository or a folder of them, see `app::repositories`.
    pub projects_repository_directories: Vec<String>,
    /// Where a new project's artifacts directory is suggested: inside
    /// the repository when relative, `artifacts` when unset; a full path
    /// (`/` or `~/`) holds a folder per repository.
    pub projects_artifacts_directory: Option<String>,
}
