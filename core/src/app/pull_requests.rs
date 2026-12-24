//! New project from a GitHub pull request's link: the repository it
//! belongs to, among those Settings lists; its branches fetched; the
//! stack it is in, if any; and a project made for each open pull request
//! of it. See `docs/suggestions/arc-pull-requests.md`. The disk and `gh`
//! work runs on the server's machine, as every project's does: a device
//! asks the server.

use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::app::projects::{self, ProjectError, ProjectNew};
use crate::app::repositories::{self, Repository, RepositoryError};
use crate::app::users::UserError;
use crate::data::app_projects::{Project, ProjectStatus};
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};
use crate::services::git_remotes::{self, BranchFetched, GitRemoteError};
use crate::services::github_cli::{GithubCli, GithubCliError, GithubPullRequest, PullRequestState};
use crate::sync;
use crate::sync::online_reads::{self, OnlineReadError};

/// The only host a link is read on.
const GITHUB_HOST: &str = "github.com";

#[derive(Debug, Error)]
pub enum PullRequestError {
    #[error("{0} is not a link to a pull request on github.com")]
    LinkInvalid(String),
    #[error("the repository is not one listed in Settings")]
    RepositoryUnknown,
    #[error("no git remote of {repository} is on github.com/{owner}/{name}")]
    RemoteMissing {
        repository: String,
        owner: String,
        name: String,
    },
    #[error("pull request #{0} is {1}, so there is nothing to work on")]
    NotOpen(u64, &'static str),
    #[error("pull request #{0} is from a fork, and Arc fetches branches of the repository alone")]
    FromFork(u64),
    #[error(transparent)]
    Github(#[from] GithubCliError),
    #[error(transparent)]
    GitRemote(#[from] GitRemoteError),
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error(transparent)]
    User(#[from] UserError),
    #[error(transparent)]
    OnlineRead(#[from] OnlineReadError),
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error("{0}")]
    Rejected(String),
}

impl From<serde_json::Error> for PullRequestError {
    fn from(error: serde_json::Error) -> PullRequestError {
        PullRequestError::Rejected(error.to_string())
    }
}

/// A pull request's link, read: `github.com/<owner>/<name>/pull/<number>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequestLink {
    pub owner: String,
    pub name: String,
    pub number: u64,
}

impl PullRequestLink {
    /// Reads the link, with or without `https://`, and with anything
    /// after the number, such as `/files`.
    pub fn parse(link: &str) -> Result<PullRequestLink, PullRequestError> {
        let invalid = || PullRequestError::LinkInvalid(link.trim().to_string());
        let trimmed = link.trim();
        let with_scheme = if trimmed.contains("://") {
            trimmed.to_string()
        } else {
            format!("https://{trimmed}")
        };
        let url = url::Url::parse(&with_scheme).map_err(|_| invalid())?;
        let host = url.host_str().unwrap_or_default();
        let host = host.strip_prefix("www.").unwrap_or(host);
        if !matches!(url.scheme(), "https" | "http") || !host.eq_ignore_ascii_case(GITHUB_HOST) {
            return Err(invalid());
        }
        let segments: Vec<&str> = url.path_segments().map_or_else(Vec::new, Iterator::collect);
        let [owner, name, "pull", number, ..] = segments.as_slice() else {
            return Err(invalid());
        };
        let number: u64 = number.parse().map_err(|_| invalid())?;
        if number == 0 || !is_github_name(owner) || !is_github_name(name) {
            return Err(invalid());
        }
        Ok(PullRequestLink {
            owner: owner.to_string(),
            name: name.to_string(),
            number,
        })
    }
}

/// Letters, digits, `-`, `_` and `.`, as GitHub's owners and repositories
/// are named.
fn is_github_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
}

/// The link read, and the listed repository it belongs to, if one is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryMatch {
    pub link: PullRequestLink,
    pub repository: Option<Repository>,
}

/// What Preview sends: the link, and the repository picked for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequestFetch {
    pub community_id: Uuid,
    pub url: String,
    pub repository_path: String,
}

/// A branch fetched, and what that did to the local branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchedBranch {
    pub branch: String,
    #[serde(flatten)]
    pub fetched: BranchFetched,
}

/// The pasted pull request, and its branches fetched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequestFetched {
    pub pull_request: GithubPullRequest,
    pub branches: Vec<FetchedBranch>,
}

/// The pull requests a project is made for, bottom to top: those of the
/// stack the pasted one is in, or the pasted one alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequestStack {
    /// The stack's number, when the pull request is in one.
    pub stack_number: Option<u64>,
    pub pull_requests: Vec<GithubPullRequest>,
    /// The other open pull requests' branches, fetched.
    pub branches: Vec<FetchedBranch>,
    /// The active projects already on a pull request's head branch, which
    /// Create opens rather than makes again.
    pub existing_projects: Vec<ExistingProject>,
}

/// An active project already on a pull request's head branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExistingProject {
    pub number: u64,
    pub project: Project,
}

/// What Create sends: the pull requests, as Preview listed them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequestProjectsNew {
    pub community_id: Uuid,
    pub repository_path: String,
    pub pull_requests: Vec<GithubPullRequest>,
}

/// The project made for a pull request, or why it could not be.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequestProject {
    pub number: u64,
    pub project: Option<Project>,
    /// Whether the project was there already, rather than made.
    pub existing: bool,
    pub error: Option<String>,
}

/// The link read, and the repository Settings lists that it belongs to:
/// the first with a remote on its GitHub repository, else the first
/// whose folder has its name. A device asks the server.
pub async fn match_repository(
    deployment: &Deployment,
    user: &User,
    community_id: Uuid,
    url: &str,
) -> Result<RepositoryMatch, PullRequestError> {
    let link = PullRequestLink::parse(url)?;
    if asks_the_server(deployment).await? {
        let encoded: String = url::form_urlencoded::byte_serialize(url.as_bytes()).collect();
        let path =
            format!("/api/pull_requests/repository?community_id={community_id}&url={encoded}");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let listed = repositories::list(deployment, user, community_id)
        .await?
        .repositories;
    let mut by_remote = None;
    for repository in &listed {
        let remote =
            git_remotes::find_github(Path::new(&repository.path), &link.owner, &link.name).await;
        if matches!(remote, Ok(Some(_))) {
            by_remote = Some(repository.clone());
            break;
        }
    }
    let repository = by_remote.or_else(|| {
        listed.into_iter().find(|repository| {
            Path::new(&repository.path)
                .file_name()
                .is_some_and(|folder| folder.to_string_lossy().eq_ignore_ascii_case(&link.name))
        })
    });
    Ok(RepositoryMatch { link, repository })
}

/// Reads the pasted pull request with `gh`, then fetches its head and
/// base branches from the repository's remote on GitHub, on the server.
pub async fn fetch(
    deployment: &Deployment,
    user: &User,
    fetch: &PullRequestFetch,
) -> Result<PullRequestFetched, PullRequestError> {
    fetch_with(deployment, user, fetch, &GithubCli::detected().await).await
}

/// `fetch`, with the `gh` given.
pub(crate) async fn fetch_with(
    deployment: &Deployment,
    user: &User,
    fetch: &PullRequestFetch,
    github: &GithubCli,
) -> Result<PullRequestFetched, PullRequestError> {
    let checked = checked(deployment, user, fetch).await?;
    let pull_request = github
        .pull_request(&checked.link.owner, &checked.link.name, checked.link.number)
        .await?;
    if pull_request.cross_repository {
        return Err(PullRequestError::FromFork(pull_request.number));
    }
    match pull_request.state {
        PullRequestState::Open => {}
        PullRequestState::Closed => {
            return Err(PullRequestError::NotOpen(pull_request.number, "closed"));
        }
        PullRequestState::Merged => {
            return Err(PullRequestError::NotOpen(pull_request.number, "merged"));
        }
    }
    let branches = fetched_branches(&checked, std::slice::from_ref(&pull_request)).await?;
    Ok(PullRequestFetched {
        pull_request,
        branches,
    })
}

/// The stack the pasted pull request is in, each of its pull requests
/// read, and the other open ones' branches fetched, on the server. The
/// pasted one alone when it is in no stack.
pub async fn fetch_stack(
    deployment: &Deployment,
    user: &User,
    fetch: &PullRequestFetch,
) -> Result<PullRequestStack, PullRequestError> {
    fetch_stack_with(deployment, user, fetch, &GithubCli::detected().await).await
}

/// `fetch_stack`, with the `gh` given.
pub(crate) async fn fetch_stack_with(
    deployment: &Deployment,
    user: &User,
    fetch: &PullRequestFetch,
    github: &GithubCli,
) -> Result<PullRequestStack, PullRequestError> {
    let checked = checked(deployment, user, fetch).await?;
    let PullRequestLink {
        owner,
        name,
        number,
    } = &checked.link;
    let stack = github.stack_of(owner, name, *number).await?;
    let numbers = stack
        .as_ref()
        .map_or_else(|| vec![*number], |stack| stack.pull_requests.clone());
    let mut pull_requests = Vec::new();
    for listed in numbers {
        pull_requests.push(github.pull_request(owner, name, listed).await?);
    }
    let others: Vec<GithubPullRequest> = pull_requests
        .iter()
        .filter(|pull_request| {
            pull_request.number != *number
                && pull_request.state == PullRequestState::Open
                && !pull_request.cross_repository
        })
        .cloned()
        .collect();
    let branches = fetched_branches(&checked, &others).await?;
    let active = projects::list(deployment, user, fetch.community_id).await?;
    let existing_projects = pull_requests
        .iter()
        .filter_map(|pull_request| {
            let project =
                active_project_on(&active, &checked.repository, &pull_request.head_branch)?;
            Some(ExistingProject {
                number: pull_request.number,
                project: project.clone(),
            })
        })
        .collect();
    Ok(PullRequestStack {
        stack_number: stack.map(|stack| stack.number),
        pull_requests,
        branches,
        existing_projects,
    })
}

/// The active project of the repository on the branch, if there is one.
fn active_project_on<'a>(
    projects: &'a [Project],
    repository_path: &str,
    branch: &str,
) -> Option<&'a Project> {
    projects.iter().find(|project| {
        project.status == ProjectStatus::Active
            && project.repository_path == repository_path
            && project.branch == branch
    })
}

/// A project for each open pull request, in order: named for its title,
/// on its head branch, from its base branch. An active project already on
/// the branch is answered instead of a new one. One that can't be made
/// says why, and the rest are still made.
pub async fn create_projects(
    deployment: &Deployment,
    user: &User,
    new: &PullRequestProjectsNew,
) -> Result<Vec<PullRequestProject>, PullRequestError> {
    let active = projects::list(deployment, user, new.community_id).await?;
    let mut made = Vec::new();
    for pull_request in &new.pull_requests {
        if pull_request.state != PullRequestState::Open {
            continue;
        }
        let repository_path = new.repository_path.trim();
        if let Some(project) =
            active_project_on(&active, repository_path, &pull_request.head_branch)
        {
            made.push(PullRequestProject {
                number: pull_request.number,
                project: Some(project.clone()),
                existing: true,
                error: None,
            });
            continue;
        }
        let project = ProjectNew {
            community_id: new.community_id,
            name: pull_request.title.clone(),
            repository_path: new.repository_path.clone(),
            branch: pull_request.head_branch.clone(),
            base_branch: pull_request.base_branch.clone(),
            artifacts_directory: String::new(),
        };
        let (project, error) = match projects::create(deployment, user, &project).await {
            Ok(project) => (Some(project), None),
            Err(ProjectError::User(error)) => return Err(error.into()),
            Err(error) => (None, Some(error.to_string())),
        };
        made.push(PullRequestProject {
            number: pull_request.number,
            project,
            existing: false,
            error,
        });
    }
    Ok(made)
}

/// `fetch`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn fetch_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    fetch: &PullRequestFetch,
) -> Result<PullRequestFetched, PullRequestError> {
    posted(deployment, server, "/api/pull_requests/fetch", fetch).await
}

/// `fetch_stack`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn fetch_stack_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    fetch: &PullRequestFetch,
) -> Result<PullRequestStack, PullRequestError> {
    posted(deployment, server, "/api/pull_requests/stack/fetch", fetch).await
}

#[cfg(feature = "sync-http")]
async fn posted<Answer: serde::de::DeserializeOwned>(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    path: &str,
    fetch: &PullRequestFetch,
) -> Result<Answer, PullRequestError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let body = serde_json::to_value(fetch)?;
    let answer = server
        .json(reqwest::Method::POST, &token, path, Some(&body))
        .await
        .map_err(|error| PullRequestError::Rejected(error.to_string()))?;
    Ok(serde_json::from_value(answer)?)
}

/// What a fetch works on, once checked: the link, the listed repository,
/// and its remote on the link's GitHub repository.
struct Checked {
    link: PullRequestLink,
    repository: String,
    remote: String,
}

/// The link read, the repository one Settings lists for a live member of
/// the community, and its remote on GitHub. Only the server's disk is
/// read, never a device's.
async fn checked(
    deployment: &Deployment,
    user: &User,
    fetch: &PullRequestFetch,
) -> Result<Checked, PullRequestError> {
    if deployment.role == Role::Device {
        return Err(PullRequestError::Rejected("online_only".to_string()));
    }
    let link = PullRequestLink::parse(&fetch.url)?;
    let listed = repositories::list(deployment, user, fetch.community_id).await?;
    let repository = listed
        .repositories
        .into_iter()
        .find(|repository| repository.path == fetch.repository_path.trim())
        .ok_or(PullRequestError::RepositoryUnknown)?;
    let remote = git_remotes::find_github(Path::new(&repository.path), &link.owner, &link.name)
        .await?
        .ok_or_else(|| PullRequestError::RemoteMissing {
            repository: repository.path.clone(),
            owner: link.owner.clone(),
            name: link.name.clone(),
        })?;
    Ok(Checked {
        link,
        repository: repository.path,
        remote,
    })
}

/// Fetches each pull request's head and base branches, once each.
async fn fetched_branches(
    checked: &Checked,
    pull_requests: &[GithubPullRequest],
) -> Result<Vec<FetchedBranch>, PullRequestError> {
    let mut branches: Vec<FetchedBranch> = Vec::new();
    for pull_request in pull_requests {
        for branch in [&pull_request.head_branch, &pull_request.base_branch] {
            if branches.iter().any(|fetched| &fetched.branch == branch) {
                continue;
            }
            let fetched =
                git_remotes::fetch_branch(Path::new(&checked.repository), &checked.remote, branch)
                    .await?;
            branches.push(FetchedBranch {
                branch: branch.clone(),
                fetched,
            });
        }
    }
    Ok(branches)
}

/// Whether this deployment asks the server: a device does, but a local
/// user's, which has no server.
async fn asks_the_server(deployment: &Deployment) -> Result<bool, PullRequestError> {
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

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use super::*;
    use crate::app::communities;
    use crate::app::community_settings::CommunitySettings;
    use crate::app::posts::tests::{personal, user};
    use crate::database::with_each_database;
    use crate::services::git_diffs::tests::git;
    use crate::services::git_worktrees::tests::init_repository;

    #[test]
    fn pull_requests_link_parse() {
        let arc = PullRequestLink {
            owner: "chrislaskey".to_string(),
            name: "arc".to_string(),
            number: 12,
        };
        for link in [
            "https://github.com/chrislaskey/arc/pull/12",
            " github.com/chrislaskey/arc/pull/12/files ",
            "https://www.github.com/chrislaskey/arc/pull/12?w=1#top",
        ] {
            assert_eq!(PullRequestLink::parse(link).expect(link), arc, "{link}");
        }
        for link in [
            "https://github.com/chrislaskey/arc/issues/12",
            "https://github.com/chrislaskey/arc/pull/0",
            "https://gitlab.com/chrislaskey/arc/pull/12",
            "ftp://github.com/chrislaskey/arc/pull/12",
            "https://github.com/chrislaskey/arc",
            "not a link",
        ] {
            assert!(PullRequestLink::parse(link).is_err(), "{link}");
        }
    }

    /// GitHub, played by a folder: an upstream repository with the stack
    /// `main` ← `one` ← `two`, and a clone of it in `code/arc`, whose
    /// remote reads as `github.com/chrislaskey/arc`.
    async fn stacked_clone(folder: &Path) -> PathBuf {
        let upstream = init_repository(folder, "upstream").await;
        for (branch, from) in [("one", "main"), ("two", "one")] {
            git(&upstream, &["checkout", "-q", "-b", branch, from]).await;
            std::fs::write(upstream.join(branch), branch).expect("written");
            git(&upstream, &["add", branch]).await;
            git(&upstream, &["commit", "-q", "-m", branch]).await;
        }
        git(&upstream, &["checkout", "-q", "main"]).await;
        let clone = folder.join("code").join("arc");
        std::fs::create_dir_all(folder.join("code")).expect("made");
        let (upstream_text, clone_text) =
            (upstream.display().to_string(), clone.display().to_string());
        git(folder, &["clone", "-q", &upstream_text, &clone_text]).await;
        let github = "git@github.com:chrislaskey/arc.git";
        git(&clone, &["remote", "set-url", "origin", github]).await;
        let instead_of = format!("url.{upstream_text}.insteadOf");
        git(&clone, &["config", &instead_of, github]).await;
        clone
    }

    /// A `gh` that answers pull requests 1, 2 and 3 (merged), and the
    /// stack 3, 1, 2.
    fn fake_gh(folder: &Path) -> GithubCli {
        let pull_request = |number: u64, state: &str, head: &str, base: &str| {
            format!(
                r#"{{"number":{number},"title":"Part {number}","url":"https://github.com/chrislaskey/arc/pull/{number}","state":"{state}","headRefName":"{head}","baseRefName":"{base}","isCrossRepository":false}}"#
            )
        };
        let script = format!(
            "#!/bin/sh\ncase \"$1 $2 $3\" in\n\
             'pr view 1') echo '{}' ;;\n\
             'pr view 2') echo '{}' ;;\n\
             'pr view 3') echo '{}' ;;\n\
             'api repos/chrislaskey/arc/stacks?pull_request=2 ') echo '[{{\"number\":5,\"pull_requests\":[{{\"number\":3}},{{\"number\":1}},{{\"number\":2}}]}}]' ;;\n\
             *) echo \"unknown: $*\" >&2; exit 1 ;;\nesac\n",
            pull_request(1, "OPEN", "one", "main"),
            pull_request(2, "OPEN", "two", "one"),
            pull_request(3, "MERGED", "zero", "main"),
        );
        let path = folder.join("gh");
        std::fs::write(&path, script).expect("written");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("made runnable");
        GithubCli::new(path.display().to_string())
    }

    #[tokio::test]
    async fn pull_requests_match_fetch_stack_and_create_projects() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let clone = stacked_clone(folder.path()).await;
            init_repository(&folder.path().join("code"), "other").await;
            let github = fake_gh(folder.path());
            let server = Deployment::new(database, Role::Server);
            let alice = user(&server, "alice@example.com").await;
            let community = personal(&server, &alice).await;
            let settings = CommunitySettings {
                projects_repository_directories: vec![
                    folder.path().join("code").display().to_string(),
                ],
                ..CommunitySettings::default()
            };
            let settings = serde_json::to_value(settings).expect("as JSON");
            communities::update_settings(&server, &alice, community, &settings)
                .await
                .expect("the settings");
            let url = "https://github.com/chrislaskey/arc/pull/2";

            let matched = match_repository(&server, &alice, community, url)
                .await
                .expect("matched");
            let repository = matched.repository.expect("a repository");
            assert_eq!(repository.path, clone.display().to_string());

            let request = PullRequestFetch {
                community_id: community,
                url: url.to_string(),
                repository_path: repository.path.clone(),
            };
            let fetched = fetch_with(&server, &alice, &request, &github)
                .await
                .expect("fetched");
            assert_eq!(fetched.pull_request.head_branch, "two");
            let branches: Vec<(&str, &BranchFetched)> = fetched
                .branches
                .iter()
                .map(|fetched| (fetched.branch.as_str(), &fetched.fetched))
                .collect();
            assert_eq!(
                branches,
                [
                    ("two", &BranchFetched::Created),
                    ("one", &BranchFetched::Created)
                ]
            );

            let stack = fetch_stack_with(&server, &alice, &request, &github)
                .await
                .expect("the stack");
            assert_eq!(stack.stack_number, Some(5));
            let numbers: Vec<u64> = stack
                .pull_requests
                .iter()
                .map(|found| found.number)
                .collect();
            assert_eq!(numbers, [3, 1, 2]);
            let fetched: Vec<&str> = stack
                .branches
                .iter()
                .map(|fetched| fetched.branch.as_str())
                .collect();
            assert_eq!(fetched, ["one", "main"], "the open others' branches");

            let new = PullRequestProjectsNew {
                community_id: community,
                repository_path: repository.path.clone(),
                pull_requests: stack.pull_requests,
            };
            let made = create_projects(&server, &alice, &new).await.expect("made");
            let made: Vec<(u64, &str, &str)> = made
                .iter()
                .map(|made| {
                    let project = made.project.as_ref().expect("a project");
                    (
                        made.number,
                        project.branch.as_str(),
                        project.base_branch.as_str(),
                    )
                })
                .collect();
            assert_eq!(made, [(1, "one", "main"), (2, "two", "one")]);
            assert!(clone.join(".worktrees/two/two").exists());

            let stack = fetch_stack_with(&server, &alice, &request, &github)
                .await
                .expect("the stack again");
            let existing: Vec<(u64, &str)> = stack
                .existing_projects
                .iter()
                .map(|existing| (existing.number, existing.project.branch.as_str()))
                .collect();
            assert_eq!(existing, [(1, "one"), (2, "two")]);
            let again = create_projects(&server, &alice, &new)
                .await
                .expect("answered");
            assert!(
                again
                    .iter()
                    .all(|made| made.existing && made.error.is_none())
            );
            let listed = projects::list(&server, &alice, community)
                .await
                .expect("listed");
            assert_eq!(listed.len(), 2, "none made again");
        })
        .await;
    }

    #[tokio::test]
    async fn pull_requests_fetch_refuses_an_unlisted_repository_and_a_merged_one() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let clone = stacked_clone(folder.path()).await;
            let github = fake_gh(folder.path());
            let server = Deployment::new(database, Role::Server);
            let alice = user(&server, "alice@example.com").await;
            let community = personal(&server, &alice).await;
            let unlisted = PullRequestFetch {
                community_id: community,
                url: "https://github.com/chrislaskey/arc/pull/2".to_string(),
                repository_path: clone.display().to_string(),
            };
            assert!(matches!(
                fetch_with(&server, &alice, &unlisted, &github).await,
                Err(PullRequestError::RepositoryUnknown)
            ));

            let settings = CommunitySettings {
                projects_repository_directories: vec![clone.display().to_string()],
                ..CommunitySettings::default()
            };
            let settings = serde_json::to_value(settings).expect("as JSON");
            communities::update_settings(&server, &alice, community, &settings)
                .await
                .expect("the settings");
            let merged = PullRequestFetch {
                url: "https://github.com/chrislaskey/arc/pull/3".to_string(),
                ..unlisted
            };
            assert!(matches!(
                fetch_with(&server, &alice, &merged, &github).await,
                Err(PullRequestError::NotOpen(3, "merged"))
            ));
        })
        .await;
    }
}
