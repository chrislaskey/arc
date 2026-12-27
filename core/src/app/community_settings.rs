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
    /// The preset prompts, edited in Settings; none for the ones Arc
    /// ships, which the pages hold so they are translated.
    pub prompt_presets: Option<Vec<PromptPreset>>,
}

/// A preset prompt: clicking its name fills a prompt box with it, in the
/// sections it is shown in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptPreset {
    pub name: String,
    pub prompt: String,
    #[serde(default = "PromptPresetSection::all")]
    pub sections: Vec<PromptPresetSection>,
}

/// A section of a project a preset may be shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptPresetSection {
    Agents,
    Code,
    Artifacts,
    Plans,
}

impl PromptPresetSection {
    /// Every section, a preset's when it names none.
    pub fn all() -> Vec<PromptPresetSection> {
        vec![
            PromptPresetSection::Agents,
            PromptPresetSection::Code,
            PromptPresetSection::Artifacts,
            PromptPresetSection::Plans,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn community_settings_prompt_presets_are_in_every_section_unless_named() {
        let settings: CommunitySettings = serde_json::from_value(serde_json::json!({
            "prompt_presets": [
                { "name": "Review", "prompt": "Review it." },
                { "name": "Screenshot", "prompt": "Take one.", "sections": ["artifacts"] },
                { "name": "Interview", "prompt": "Ask me.", "sections": ["plans"] },
            ]
        }))
        .expect("settings");
        let presets = settings.prompt_presets.expect("presets");
        assert_eq!(presets[0].sections, PromptPresetSection::all());
        assert_eq!(presets[1].sections, [PromptPresetSection::Artifacts]);
        assert_eq!(presets[2].sections, [PromptPresetSection::Plans]);
        let unknown = serde_json::from_value::<CommunitySettings>(serde_json::json!({
            "prompt_presets": [{ "name": "x", "prompt": "y", "sections": ["home"] }]
        }));
        assert!(unknown.is_err());
    }
}
