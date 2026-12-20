//! What every reactions table shares, see `docs/design/reactions.md`: a
//! reaction is a row of its resource's own table, `app_posts_reactions`
//! say, an emoji or a file, given in a community. This module says which
//! reactions a community allows, and counts them for a page; each table
//! keeps its rows, events and sync.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::community_settings::CommunitySettings;
use crate::helpers::emojis;

/// Whether the community's settings allow the reaction, an emoji as it
/// is kept or a file: every emoji unless they list some, and the files
/// they list.
pub fn allows(settings: &CommunitySettings, emoji: Option<&str>, file_id: Option<Uuid>) -> bool {
    match (emoji, file_id) {
        (Some(emoji), None) => settings.reactions_emojis.as_ref().is_none_or(|listed| {
            listed
                .iter()
                .any(|allowed| emojis::one_as_kept(allowed) == Some(emoji))
        }),
        (None, Some(file_id)) => settings.reactions_file_ids.contains(&file_id),
        _ => false,
    }
}

/// A row of any reactions table, as counting reads it.
pub trait Reaction {
    fn id(&self) -> Uuid;
    fn user_id(&self) -> Uuid;
    fn emoji(&self) -> Option<&str>;
    fn file_id(&self) -> Option<Uuid>;
}

impl<R: Reaction> Reaction for &R {
    fn id(&self) -> Uuid {
        (*self).id()
    }

    fn user_id(&self) -> Uuid {
        (*self).user_id()
    }

    fn emoji(&self) -> Option<&str> {
        (*self).emoji()
    }

    fn file_id(&self) -> Option<Uuid> {
        (*self).file_id()
    }
}

/// What a reaction is: one emoji, or a file of the community.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReactionNew {
    Emoji(String),
    File(Uuid),
}

impl ReactionNew {
    /// The reaction with its emoji as it is kept, "❤" as "❤️", so an
    /// event carries what the row will hold. An emoji that is not one is
    /// left for the table's check to refuse.
    pub fn as_kept(&self) -> ReactionNew {
        match self {
            ReactionNew::Emoji(emoji) => {
                ReactionNew::Emoji(emojis::one_as_kept(emoji).unwrap_or(emoji).to_string())
            }
            ReactionNew::File(file_id) => ReactionNew::File(*file_id),
        }
    }
}

/// One reaction given, the emoji or the file, how many gave it, and the
/// user's own row of it, for taking it back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactionCount {
    pub emoji: Option<String>,
    pub file_id: Option<Uuid>,
    pub count: usize,
    pub mine: Option<Uuid>,
}

/// A resource's reactions in one of its communities, counted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactionCountsInCommunity {
    pub community_id: Uuid,
    pub counts: Vec<ReactionCount>,
}

/// The rows counted by reaction, most given first, then the one given
/// first. The rows are live, newest first, as a list answers them.
pub fn count<R: Reaction>(rows: &[R], user_id: Uuid) -> Vec<ReactionCount> {
    let mut counts: Vec<ReactionCount> = Vec::new();
    for row in rows.iter().rev() {
        let same = counts.iter().position(|counted| {
            counted.emoji.as_deref() == row.emoji() && counted.file_id == row.file_id()
        });
        let index = same.unwrap_or_else(|| {
            counts.push(ReactionCount {
                emoji: row.emoji().map(str::to_string),
                file_id: row.file_id(),
                count: 0,
                mine: None,
            });
            counts.len() - 1
        });
        let counted = &mut counts[index];
        counted.count += 1;
        if row.user_id() == user_id {
            counted.mine = Some(row.id());
        }
    }
    counts.sort_by_key(|counted| std::cmp::Reverse(counted.count));
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Row {
        id: Uuid,
        user_id: Uuid,
        emoji: Option<&'static str>,
        file_id: Option<Uuid>,
    }

    impl Reaction for Row {
        fn id(&self) -> Uuid {
            self.id
        }
        fn user_id(&self) -> Uuid {
            self.user_id
        }
        fn emoji(&self) -> Option<&str> {
            self.emoji
        }
        fn file_id(&self) -> Option<Uuid> {
            self.file_id
        }
    }

    fn row(user_id: Uuid, emoji: Option<&'static str>, file_id: Option<Uuid>) -> Row {
        Row {
            id: Uuid::now_v7(),
            user_id,
            emoji,
            file_id,
        }
    }

    #[test]
    fn reactions_count_groups_most_given_first_with_mine() {
        let me = Uuid::now_v7();
        let other = Uuid::now_v7();
        let file = Uuid::now_v7();
        // Newest first, as a list answers them
        let rows = vec![
            row(me, Some("🔥"), None),
            row(other, None, Some(file)),
            row(other, Some("🔥"), None),
            row(other, Some("❤️"), None),
        ];

        let counts = count(&rows, me);

        assert_eq!(counts.len(), 3);
        assert_eq!(counts[0].emoji.as_deref(), Some("🔥"));
        assert_eq!(counts[0].count, 2);
        assert_eq!(counts[0].mine, Some(rows[0].id));
        assert_eq!(counts[1].emoji.as_deref(), Some("❤️"));
        assert_eq!(counts[1].mine, None);
        assert_eq!(counts[2].file_id, Some(file));
    }

    #[test]
    fn reactions_allows_every_emoji_and_no_file_by_default() {
        let settings = CommunitySettings::default();
        assert!(allows(&settings, Some("🔥"), None));
        assert!(!allows(&settings, None, Some(Uuid::now_v7())));
    }

    #[test]
    fn reactions_allows_the_emojis_and_files_listed() {
        let file = Uuid::now_v7();
        // An app adds settings keys of its own
        #[allow(clippy::needless_update)]
        let settings = CommunitySettings {
            reactions_emojis: Some(vec!["❤".to_string(), "🔥".to_string()]),
            reactions_file_ids: vec![file],
            ..CommunitySettings::default()
        };
        assert!(allows(&settings, Some("❤️"), None), "as kept");
        assert!(allows(&settings, Some("🔥"), None));
        assert!(!allows(&settings, Some("😂"), None));
        assert!(allows(&settings, None, Some(file)));
        assert!(!allows(&settings, None, Some(Uuid::now_v7())));
        let none = CommunitySettings {
            reactions_emojis: Some(Vec::new()),
            ..CommunitySettings::default()
        };
        assert!(
            !allows(&none, Some("🔥"), None),
            "an empty list allows none"
        );
    }

    #[test]
    fn reactions_count_none() {
        assert!(count::<Row>(&[], Uuid::now_v7()).is_empty());
    }
}
