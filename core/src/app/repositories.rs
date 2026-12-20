//! The repositories New project offers, found in the directories listed
//! in the community's settings (`projects_repository_directories`). Each
//! listed directory is a repository, or a folder of them looked into one
//! level deep. Only main checkouts are offered, not worktrees. The disk
//! read is always the server's, where projects' worktrees are made: a
//! device asks the server, see `docs/suggestions/arc-projects-and-review.md`.
//! Brought over from Code Reviewer's session directories.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::app::communities::{self, CommunityError};
use crate::app::community_settings::CommunitySettings;
use crate::app::users::UserError;
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};
use crate::sync;
use crate::sync::online_reads::{self, OnlineReadError};

/// Where artifacts go when the community's settings name no directory.
const DEFAULT_ARTIFACTS_DIRECTORY: &str = "artifacts";

#[derive(Debug, Error)]
pub enum RepositoryError {
    #[error(transparent)]
    Community(#[from] CommunityError),
    #[error(transparent)]
    User(#[from] UserError),
    #[error(transparent)]
    OnlineRead(#[from] OnlineReadError),
}

/// The listed directories, and the repositories found in them.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct RepositoriesList {
    pub directories: Vec<RepositoryDirectory>,
    /// Every repository found, once each, sorted by label.
    pub repositories: Vec<Repository>,
}

/// One listed directory, as found on disk.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct RepositoryDirectory {
    /// As listed, `~` kept.
    pub path: String,
    /// Whether it starts with `/` or `~/`. A relative path is never read.
    pub full_path: bool,
    /// Whether the directory is there.
    pub exists: bool,
    /// The repositories in it, or 1 when it is one.
    pub repository_count: usize,
}

/// A repository a new project can be a worktree of.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Repository {
    /// Its full path.
    pub path: String,
    /// Its folder's name, with its parent folder when another has the same name.
    pub label: String,
    /// Where its projects' artifacts directories go, one folder per project.
    pub artifacts_directory: String,
}

/// The repositories in the directories the community's settings list,
/// on the server's disk, for a live member of it: not found for anyone
/// else. A device asks the server.
pub async fn list(
    deployment: &Deployment,
    user: &User,
    community_id: Uuid,
) -> Result<RepositoriesList, RepositoryError> {
    if asks_the_server(deployment).await? {
        let path = format!("/api/repositories?community_id={community_id}");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let community = communities::get(deployment, user, community_id).await?;
    if community.membership.is_none() {
        return Err(CommunityError::NotFound { id: community_id }.into());
    }
    let home = std::env::var("HOME").ok();
    Ok(list_in(&community.community.settings, home.as_deref()).await)
}

/// Whether this deployment asks the server for repositories: a device
/// does, but a local user's, which has no server.
async fn asks_the_server(deployment: &Deployment) -> Result<bool, RepositoryError> {
    if deployment.role == Role::Server {
        return Ok(false);
    }
    if sync::status(deployment)
        .await
        .map_err(OnlineReadError::from)?
        .local
    {
        return Err(UserError::LocalUser.into());
    }
    Ok(true)
}

/// The repository at the path, if it is one the community's settings
/// list: what a new project may be a worktree of.
pub(crate) async fn find_listed(settings: &CommunitySettings, path: &str) -> Option<Repository> {
    let home = std::env::var("HOME").ok();
    list_in(settings, home.as_deref())
        .await
        .repositories
        .into_iter()
        .find(|repository| repository.path == path)
}

async fn list_in(settings: &CommunitySettings, home: Option<&str>) -> RepositoriesList {
    let mut directories = Vec::new();
    let mut found: Vec<PathBuf> = Vec::new();
    for listed in &settings.projects_repository_directories {
        let path = listed.trim();
        let full_path = is_full_path(path);
        let expanded = expand_home(path, home);
        let repositories = if full_path {
            list_main_checkouts(&expanded).await
        } else {
            Vec::new()
        };
        directories.push(RepositoryDirectory {
            path: path.to_string(),
            full_path,
            exists: full_path
                && tokio::fs::metadata(&expanded)
                    .await
                    .is_ok_and(|metadata| metadata.is_dir()),
            repository_count: repositories.len(),
        });
        for repository in repositories {
            if !found.contains(&repository) {
                found.push(repository);
            }
        }
    }
    let artifacts_setting = settings.projects_artifacts_directory.as_deref();
    let repositories = label_repositories(&found, home)
        .into_iter()
        .map(|(path, label)| Repository {
            artifacts_directory: artifacts_directory(artifacts_setting, &path, home)
                .display()
                .to_string(),
            path: path.display().to_string(),
            label,
        })
        .collect();
    RepositoriesList {
        directories,
        repositories,
    }
}

/// `directory` and its first-level subdirectories that are a main
/// checkout, with a `.git` directory (a worktree's `.git` is a file).
/// Hidden subdirectories are skipped.
async fn list_main_checkouts(directory: &Path) -> Vec<PathBuf> {
    let mut repositories = Vec::new();
    if is_main_checkout(directory).await {
        repositories.push(directory.to_path_buf());
    }
    let Ok(mut entries) = tokio::fs::read_dir(directory).await else {
        return repositories;
    };
    let mut subdirectories = Vec::new();
    while let Ok(Some(entry)) = entries.next_entry().await {
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if !hidden {
            subdirectories.push(entry.path());
        }
    }
    subdirectories.sort();
    for path in subdirectories {
        if is_main_checkout(&path).await {
            repositories.push(path);
        }
    }
    repositories
}

async fn is_main_checkout(directory: &Path) -> bool {
    tokio::fs::metadata(directory.join(".git"))
        .await
        .is_ok_and(|metadata| metadata.is_dir())
}

/// Where a repository's projects' artifacts go: `setting` inside the
/// repository when relative, or a folder named for the repository in it
/// when a full path.
fn artifacts_directory(setting: Option<&str>, repository: &Path, home: Option<&str>) -> PathBuf {
    let setting = setting
        .map(str::trim)
        .filter(|setting| !setting.is_empty())
        .unwrap_or(DEFAULT_ARTIFACTS_DIRECTORY);
    if is_full_path(setting) {
        let name = repository.file_name().unwrap_or(repository.as_os_str());
        expand_home(setting, home).join(name)
    } else {
        repository.join(setting)
    }
}

/// Each repository labeled by its folder's name, with its parent folder
/// (`~` for the home directory) when the name is not unique; sorted by label.
fn label_repositories(paths: &[PathBuf], home: Option<&str>) -> Vec<(PathBuf, String)> {
    let name_of = |path: &Path| {
        path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    };
    let mut name_counts: BTreeMap<String, usize> = BTreeMap::new();
    for path in paths {
        *name_counts.entry(name_of(path)).or_default() += 1;
    }
    let mut labeled: Vec<(PathBuf, String)> = paths
        .iter()
        .map(|path| {
            let name = name_of(path);
            let label = if name_counts[&name] > 1 {
                let parent = path.parent().unwrap_or(path);
                format!("{name} ({})", shorten_home(parent, home))
            } else {
                name
            };
            (path.clone(), label)
        })
        .collect();
    labeled.sort_by_key(|(_, label)| label.to_lowercase());
    labeled
}

fn is_full_path(path: &str) -> bool {
    path == "~" || path.starts_with("~/") || path.starts_with('/')
}

/// `path` with a leading `~` as the home directory.
fn expand_home(path: &str, home: Option<&str>) -> PathBuf {
    match (path.strip_prefix('~'), home) {
        (Some(""), Some(home)) => PathBuf::from(home),
        (Some(rest), Some(home)) if rest.starts_with('/') => {
            PathBuf::from(home).join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(path),
    }
}

/// `path` with the home directory written as `~`.
fn shorten_home(path: &Path, home: Option<&str>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(directories: &[&Path], artifacts: Option<&str>) -> CommunitySettings {
        CommunitySettings {
            projects_repository_directories: directories
                .iter()
                .map(|path| path.display().to_string())
                .collect(),
            projects_artifacts_directory: artifacts.map(str::to_string),
            ..CommunitySettings::default()
        }
    }

    #[tokio::test]
    async fn repositories_list_a_folder_of_them_and_one_listed_alone() {
        let folder = tempfile::tempdir().expect("a folder");
        let code = folder.path().join("code");
        for repository in ["one", "two", ".hidden"] {
            std::fs::create_dir_all(code.join(repository).join(".git")).expect("made");
        }
        std::fs::create_dir_all(code.join("notes")).expect("made");
        let worktree = code.join("worktree");
        std::fs::create_dir_all(&worktree).expect("made");
        std::fs::write(worktree.join(".git"), "gitdir: elsewhere").expect("written");
        let alone = folder.path().join("elsewhere").join("three");
        std::fs::create_dir_all(alone.join(".git")).expect("made");
        let missing = folder.path().join("missing");
        let one = code.join("one");

        let found = list_in(&settings(&[&code, &alone, &one, &missing], None), None).await;

        let counts: Vec<(bool, usize)> = found
            .directories
            .iter()
            .map(|directory| (directory.exists, directory.repository_count))
            .collect();
        assert_eq!(counts, [(true, 2), (true, 1), (true, 1), (false, 0)]);
        let labels: Vec<&str> = found
            .repositories
            .iter()
            .map(|repository| repository.label.as_str())
            .collect();
        assert_eq!(labels, ["one", "three", "two"], "once each, no worktree");
    }

    #[tokio::test]
    async fn repositories_never_read_a_relative_directory() {
        let found = list_in(&settings(&[Path::new("code")], None), None).await;
        assert_eq!(
            found.directories,
            [RepositoryDirectory {
                path: "code".to_string(),
                full_path: false,
                exists: false,
                repository_count: 0,
            }]
        );
    }

    #[test]
    fn repositories_artifacts_directory_is_inside_the_repository_unless_a_full_path() {
        let repository = Path::new("/home/me/code/arc");
        let home = Some("/home/me");
        assert_eq!(
            artifacts_directory(None, repository, home),
            Path::new("/home/me/code/arc/artifacts")
        );
        assert_eq!(
            artifacts_directory(Some(" notes/arc "), repository, home),
            Path::new("/home/me/code/arc/notes/arc")
        );
        assert_eq!(
            artifacts_directory(Some("~/artifacts"), repository, home),
            Path::new("/home/me/artifacts/arc")
        );
        assert_eq!(
            artifacts_directory(Some("/srv/artifacts"), repository, home),
            Path::new("/srv/artifacts/arc")
        );
    }

    #[test]
    fn repositories_label_by_name_and_parent_when_repeated() {
        let paths = [
            PathBuf::from("/home/me/code/web"),
            PathBuf::from("/home/me/code/api"),
            PathBuf::from("/home/me/work/api"),
            PathBuf::from("/srv/Arc"),
        ];
        let labels: Vec<String> = label_repositories(&paths, Some("/home/me"))
            .into_iter()
            .map(|(_, label)| label)
            .collect();
        assert_eq!(labels, ["api (~/code)", "api (~/work)", "Arc", "web"]);
    }

    #[test]
    fn repositories_expand_home() {
        let home = Some("/home/me");
        assert_eq!(expand_home("~", home), Path::new("/home/me"));
        assert_eq!(expand_home("~/code", home), Path::new("/home/me/code"));
        assert_eq!(expand_home("~code", home), Path::new("~code"));
        assert_eq!(expand_home("/opt", home), Path::new("/opt"));
    }
}
