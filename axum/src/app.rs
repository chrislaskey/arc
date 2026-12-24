//! The app's routes, one module per resource at the path of the core
//! module it calls, `app::posts` for `app_core::app::posts`.

pub mod agents;
pub mod agents_messages;
pub mod agents_prompt_images;
pub mod agents_prompts;
pub mod agents_statuses;
pub mod agents_terminal_windows;
pub mod agents_terminals;
pub mod avatars;
pub mod code_changes;
pub mod comments;
pub mod communities;
pub mod communities_feed;
pub mod current_community;
pub mod current_user;
pub mod feeds;
pub mod feeds_viewed;
pub mod files;
pub mod files_reactions;
pub mod github_cli;
pub mod invites;
pub mod join_requests;
pub mod memberships;
pub mod personal_feed;
pub mod posts;
pub mod posts_communities;
pub mod posts_reactions;
pub mod projects;
pub mod projects_commits;
pub mod projects_rebases;
pub mod pull_requests;
pub mod repositories;
pub mod reviews;
pub mod reviews_answers;
pub mod reviews_comments;
pub mod reviews_messages;
