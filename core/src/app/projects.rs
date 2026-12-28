//! Projects: one feature each, a branch in a git worktree of a
//! repository, in a community, seen by its live members. See
//! `docs/suggestions/arc-projects-and-review.md`. An online table, see
//! `docs/design/sync-modes.md`: no device holds it, so a device reads
//! projects from the server and sends each write to it at once,
//! `sync::online_reads` and `sync::online_writes`. A local user has no
//! server, so has no projects.
//!
//! Creating a project makes its worktree on the server's machine, as
//! the event is applied: the repository must be one the community's
//! settings list, see `app::repositories`. Merge and Close are
//! updates of its status: each runs git on the worktree and stops the
//! project's agents as the event is applied.

use std::path::Path;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use uuid::Uuid;

use crate::app::agents::{self, AgentSettings};
use crate::app::memberships;
use crate::app::repositories;
use crate::app::users::UserError;
use crate::data::app_agents;
use crate::data::app_communities;
use crate::data::app_events::{self, Conflicts, Event, EventKind, Fields};
use crate::data::app_projects::{
    self, AcceptedProject, Project, ProjectInvalid, ProjectStatus, TABLE,
};
use crate::data::app_users::User;
use crate::database::Transaction;
use crate::deployment::{Deployment, Role, now};
use crate::helpers::json;
use crate::services::git_worktrees;
use crate::sync::event_table::{EventTable, Mode, Owner};
use crate::sync::events::{self, Answer, AnswerStatus};
use crate::sync::online_reads::{self, OnlineReadError};
use crate::sync::online_writes::{self, OnlineWriteError};
use crate::sync::synced_table::TableError;
use crate::sync::{self, TableRow};

/// The fields an event may set when it creates a project. The server
/// sets the worktree's path and the status.
const CREATE_FIELDS: &[&str] = &[
    "community_id",
    "name",
    "repository_path",
    "branch",
    "base_branch",
    "artifacts_directory",
];
/// The field an event may set when it merges or closes a project.
const STATUS_FIELDS: &[&str] = &["status"];
/// Where a refusal from the worktree starts its reason.
const WORKTREE_REFUSAL: &str = "worktree: ";

/// What New project asks for. A blank branch is made from the name, and
/// a blank artifacts directory is the repository's default, a folder
/// named for the branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectNew {
    pub community_id: Uuid,
    pub name: String,
    pub repository_path: String,
    #[serde(default)]
    pub branch: String,
    pub base_branch: String,
    #[serde(default)]
    pub artifacts_directory: String,
}

#[derive(Debug, Error)]
pub enum ProjectError {
    #[error("project {id} not found")]
    NotFound { id: Uuid },
    #[error(transparent)]
    Validation(#[from] ProjectInvalid),
    #[error("you are not a member of this project's community")]
    NotAMember,
    #[error("the repository is not one listed in Settings")]
    RepositoryUnknown,
    #[error("{0}")]
    Worktree(String),
    #[error("{0}")]
    Invalid(String),
    #[error("the change was refused: {0}")]
    Rejected(String),
    #[error(transparent)]
    User(#[from] UserError),
    #[error(transparent)]
    OnlineRead(#[from] OnlineReadError),
    #[error(transparent)]
    OnlineWrite(OnlineWriteError),
    #[error(transparent)]
    Record(#[from] crate::sync::events::RecordError),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

/// A refusal by its reason, as the server answers it.
fn refused(reason: String) -> ProjectError {
    if let Some(error) = reason.strip_prefix(WORKTREE_REFUSAL) {
        return ProjectError::Worktree(error.to_string());
    }
    if let Some(error) = reason.strip_prefix("invalid: ") {
        return ProjectError::Invalid(error.to_string());
    }
    match reason.as_str() {
        "not_a_member" => ProjectError::NotAMember,
        "unknown_repository" => ProjectError::RepositoryUnknown,
        _ => ProjectError::Rejected(reason),
    }
}

impl From<OnlineWriteError> for ProjectError {
    fn from(error: OnlineWriteError) -> ProjectError {
        match error {
            OnlineWriteError::Rejected(reason) => refused(reason),
            error => ProjectError::OnlineWrite(error),
        }
    }
}

impl From<serde_json::Error> for ProjectError {
    fn from(error: serde_json::Error) -> ProjectError {
        ProjectError::Invalid(error.to_string())
    }
}

/// The projects in the community, newest first: none unless the user is
/// a live member of it.
pub async fn list(
    deployment: &Deployment,
    user: &User,
    community_id: Uuid,
) -> Result<Vec<Project>, ProjectError> {
    if asks_the_server(deployment).await? {
        let path = format!("/api/projects?community_id={community_id}");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let mut tx = deployment.begin().await?;
    let projects = app_projects::list_visible_in_community(&mut tx, user.id, community_id).await?;
    tx.commit().await?;
    Ok(projects)
}

/// One project in a community the user is a live member of.
pub async fn get(deployment: &Deployment, user: &User, id: Uuid) -> Result<Project, ProjectError> {
    if asks_the_server(deployment).await? {
        let path = format!("/api/projects/{id}");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let mut tx = deployment.begin().await?;
    let project = app_projects::get_visible(&mut tx, user.id, id).await?;
    tx.commit().await?;
    project.ok_or(ProjectError::NotFound { id })
}

/// Makes a project of the user's, in a community they are a live member
/// of: its worktree and branch on the server's machine, then its row.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    new: &ProjectNew,
) -> Result<Project, ProjectError> {
    let name = app_projects::checked_name(&new.name)?;
    let event = Event::create(
        TABLE,
        Uuid::now_v7(),
        json::object_fields(json!({
            "community_id": new.community_id,
            "name": name,
            "repository_path": new.repository_path.trim(),
            "branch": new.branch.trim(),
            "base_branch": new.base_branch.trim(),
            "artifacts_directory": new.artifacts_directory.trim(),
        })),
        now(),
    );
    let written = written(deployment, user, event, None).await?;
    written.checked()?;
    written
        .project
        .ok_or_else(|| ProjectError::Invalid("no project in the answer".to_string()))
}

/// Merges the project's branch into its base branch, a fast-forward,
/// then removes the worktree, deletes the branch and stops its agents,
/// on the server's machine. The project stays, merged.
pub async fn merge(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
) -> Result<Project, ProjectError> {
    finish_with(deployment, user, id, ProjectStatus::Merged, None).await
}

/// Removes the project's worktree and stops its agents, on the server's
/// machine, keeping its branch. The project stays, closed. When the
/// worktree's folder is already gone, as when it was removed outside
/// Arc, git forgets it and nothing else on disk changes.
pub async fn close(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
) -> Result<Project, ProjectError> {
    finish_with(deployment, user, id, ProjectStatus::Closed, None).await
}

/// `merge` or `close`, with the terminal settings given, or detected on
/// the server when none are.
pub(crate) async fn finish_with(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
    status: ProjectStatus,
    settings: Option<AgentSettings>,
) -> Result<Project, ProjectError> {
    let project = get(deployment, user, id).await?;
    let made_at = now();
    let event = Event::update(
        TABLE,
        project.id,
        project.version,
        json::object_fields(json!({ "status": project.status })),
        json::object_fields(json!({ "status": status })),
        made_at,
    );
    let written = written(deployment, user, event, settings).await?;
    written.checked()?;
    written
        .project
        .ok_or_else(|| ProjectError::Invalid("no project in the answer".to_string()))
}

/// The project, when it is active: one merged or closed has no worktree
/// to run git in.
pub(crate) async fn get_active(
    deployment: &Deployment,
    user: &User,
    id: Uuid,
) -> Result<Project, ProjectError> {
    let project = get(deployment, user, id).await?;
    if project.status != ProjectStatus::Active {
        let status = project.status.as_str();
        return Err(ProjectError::Invalid(format!(
            "the project is {status}, so it has no worktree"
        )));
    }
    Ok(project)
}

/// The branch made from a project's name: lowercase words joined by `-`.
pub fn branch_from_name(name: &str) -> String {
    name.to_lowercase()
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Whether this deployment asks the server for projects: a device does,
/// but a local user's, which has no server.
pub(crate) async fn asks_the_server(deployment: &Deployment) -> Result<bool, ProjectError> {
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

/// The event written: sent to the server from a device, applied here on
/// the server.
async fn written(
    deployment: &Deployment,
    user: &User,
    event: Event,
    settings: Option<AgentSettings>,
) -> Result<Written, ProjectError> {
    if asks_the_server(deployment).await? {
        let row = online_writes::send(deployment, user, event).await?;
        let project = row.map(|row| serde_json::from_value(row.row)).transpose()?;
        return Ok(Written {
            answer: None,
            project,
        });
    }
    let mut tx = deployment.begin().await?;
    let settings = match &settings {
        Some(settings) => settings,
        None => AgentSettings::detected().await,
    };
    let applied = apply_in(&mut tx, deployment.role, user, &event, settings).await?;
    tx.commit().await?;
    Ok(Written {
        answer: Some(applied.answer),
        project: applied.project,
    })
}

/// A write's outcome: the answer when it was applied here, as a sent
/// one's refusal is already the error, and the project as it now stands.
struct Written {
    answer: Option<Answer>,
    project: Option<Project>,
}

impl Written {
    /// Nothing, unless the answer refused the write.
    fn checked(&self) -> Result<(), ProjectError> {
        let Some(answer) = &self.answer else {
            return Ok(());
        };
        match answer.status {
            AnswerStatus::Applied | AnswerStatus::Conflict => Ok(()),
            AnswerStatus::Rejected => Err(refused(
                answer
                    .reason
                    .clone()
                    .unwrap_or_else(|| "rejected".to_string()),
            )),
        }
    }
}

/// The project as it travels on the wire.
pub fn table_row(project: &Project) -> Result<TableRow, ProjectError> {
    Ok(TableRow {
        table: TABLE.to_string(),
        row: serde_json::to_value(project)?,
    })
}

/// An event applied: the answer, and the project as it now stands.
struct Applied {
    answer: Answer,
    project: Option<Project>,
}

/// Applies the event in the transaction, on the server: checks its
/// fields, that the user is a live member of the community and that the
/// repository is one its settings list, makes the worktree, writes the
/// row, and records the answer. A device holds no projects, so applies
/// none. An update merges or closes the project, see `finished_in`.
async fn apply_in(
    tx: &mut Transaction,
    role: Role,
    user: &User,
    event: &Event,
    settings: &AgentSettings,
) -> Result<Applied, ProjectError> {
    if role == Role::Device {
        return rejected(event, "online_only", None);
    }
    if let Some(recorded) = app_events::get(tx, event.id).await? {
        let project = app_projects::get(tx, event.row_id).await?;
        let server = project.as_ref().map(table_row).transpose()?;
        return Ok(Applied {
            answer: recorded.answer(server),
            project,
        });
    }
    if event.kind == EventKind::Update {
        return finished_in(tx, role, user, event, settings).await;
    }
    if let Some(reason) = events::not_editable(&event.changes, CREATE_FIELDS) {
        return rejected(event, reason, None);
    }
    if let Some(existing) = app_projects::get(tx, event.row_id).await? {
        return rejected(event, "exists", Some(existing));
    }
    let now = now();
    let blank = Project {
        id: event.row_id,
        community_id: Uuid::nil(),
        user_id: user.id,
        name: String::new(),
        repository_path: String::new(),
        branch: String::new(),
        base_branch: String::new(),
        worktree_path: String::new(),
        artifacts_directory: String::new(),
        status: app_projects::ProjectStatus::Active,
        inserted_at: event.row_inserted_at(now),
        updated_at: now,
        version: 1,
        deleted_at: None,
    };
    let mut project = match blank.with_fields(&event.changes) {
        Ok(project) => project,
        Err(error) => return rejected(event, format!("invalid: {error}"), None),
    };
    let membership = memberships::get_live_in(tx, user.id, project.community_id)
        .await
        .map_err(|error| ProjectError::Invalid(error.to_string()))?;
    let community = app_communities::get(tx, user.id, project.community_id).await?;
    let (Some(_), Some(community)) = (membership, community) else {
        return rejected(event, "not_a_member", None);
    };
    let Some(repository) =
        repositories::find_listed(&community.settings, project.repository_path.trim()).await
    else {
        return rejected(event, "unknown_repository", None);
    };
    if project.branch.trim().is_empty() {
        project.branch = branch_from_name(&project.name);
    }
    let branch = project.branch.trim().to_string();
    if project.artifacts_directory.trim().is_empty() {
        project.artifacts_directory = Path::new(&repository.artifacts_directory)
            .join(&branch)
            .display()
            .to_string();
    }
    project.repository_path = repository.path.clone();
    project.worktree_path = git_worktrees::path_for(Path::new(&repository.path), &branch)
        .display()
        .to_string();
    let accepted = match AcceptedProject::new(project) {
        Ok(accepted) => accepted,
        Err(error) => return rejected(event, format!("invalid: {error}"), None),
    };
    let added = git_worktrees::add(
        Path::new(&repository.path),
        &branch,
        &accepted.row().base_branch,
    )
    .await;
    if let Err(error) = added {
        return rejected(event, format!("{WORKTREE_REFUSAL}{error}"), None);
    }
    let project = app_projects::create(tx, role, accepted).await?;
    let answer = Answer::applied(
        event.id,
        project.version,
        Conflicts::new(),
        table_row(&project)?,
    );
    events::record(tx, user.id, event, &answer).await?;
    Ok(Applied {
        answer,
        project: Some(project),
    })
}

/// Applies a merge or a close, the one change a project takes: its
/// status, from active. Runs git on the worktree first, then stops the
/// project's agents, then writes the status. Git refuses a worktree
/// with uncommitted changes, and a merge that is not a fast-forward. A
/// close of a worktree whose folder is gone prunes it instead: a
/// repository that is gone too is no reason to keep the project open.
async fn finished_in(
    tx: &mut Transaction,
    role: Role,
    user: &User,
    event: &Event,
    settings: &AgentSettings,
) -> Result<Applied, ProjectError> {
    if let Some(reason) = events::not_editable(&event.changes, STATUS_FIELDS) {
        return rejected(event, reason, None);
    }
    let status = event
        .changes
        .get("status")
        .and_then(|value| serde_json::from_value::<ProjectStatus>(value.clone()).ok());
    let Some(status @ (ProjectStatus::Merged | ProjectStatus::Closed)) = status else {
        return rejected(event, "not_editable", None);
    };
    let Some(project) = app_projects::get_visible(tx, user.id, event.row_id).await? else {
        return rejected(event, "not_found", None);
    };
    if project.status != ProjectStatus::Active {
        return rejected(event, "invalid: the project is not active", Some(project));
    }
    let repository = Path::new(&project.repository_path);
    let worktree = Path::new(&project.worktree_path);
    let finished = match status {
        ProjectStatus::Merged => {
            git_worktrees::merge(repository, worktree, &project.branch, &project.base_branch).await
        }
        _ if worktree_missing(worktree).await => {
            if let Err(error) = git_worktrees::prune(repository).await {
                tracing::warn!(project = %project.id, %error, "worktree prune failed");
            }
            Ok(())
        }
        _ => git_worktrees::remove(repository, worktree, &project.branch).await,
    };
    if let Err(error) = finished {
        return rejected(event, format!("{WORKTREE_REFUSAL}{error}"), Some(project));
    }
    for agent in app_agents::list_visible_in_project(tx, user.id, project.id).await? {
        agents::stop_terminal(settings, &agent).await;
        app_agents::delete(tx, role, agent.id, now()).await?;
    }
    let project = app_projects::update_status(tx, role, project.id, status).await?;
    let answer = Answer::applied(
        event.id,
        project.version,
        Conflicts::new(),
        table_row(&project)?,
    );
    events::record(tx, user.id, event, &answer).await?;
    Ok(Applied {
        answer,
        project: Some(project),
    })
}

/// Whether the worktree's folder is gone. When the disk can't tell, it
/// is taken as there, so git is asked.
pub(crate) async fn worktree_missing(worktree: &Path) -> bool {
    matches!(tokio::fs::try_exists(worktree).await, Ok(false))
}

fn rejected(
    event: &Event,
    reason: impl Into<String>,
    project: Option<Project>,
) -> Result<Applied, ProjectError> {
    let server = project.as_ref().map(table_row).transpose()?;
    Ok(Applied {
        answer: Answer::rejected(event.id, reason, server),
        project,
    })
}

impl Project {
    /// The project with the fields written over it, not yet checked.
    fn with_fields(&self, changes: &Fields) -> Result<Project, ProjectError> {
        let mut all = json::object_fields(serde_json::to_value(self)?);
        for (name, value) in changes {
            all.insert(name.clone(), value.clone());
        }
        Ok(serde_json::from_value(Value::Object(all))?)
    }
}

/// Projects as an online table, see `online_tables`.
pub struct Online;

#[async_trait]
impl EventTable for Online {
    fn table(&self) -> &'static str {
        TABLE
    }

    fn mode(&self) -> Mode {
        Mode::Online
    }

    fn owner(&self) -> Owner {
        Owner::Communities
    }

    async fn apply_in(
        &self,
        tx: &mut Transaction,
        role: Role,
        user: &User,
        event: &Event,
    ) -> Result<Answer, TableError> {
        let settings = AgentSettings::detected().await;
        Ok(apply_in(tx, role, user, event, settings).await?.answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::agents::tests::{new_agent, project_in, test_settings};
    use crate::app::communities;
    use crate::app::community_settings::CommunitySettings;
    use crate::app::posts::tests::{personal, user};
    use crate::app::users;
    use crate::data::app_agents::AgentProgram;
    use crate::database::{Database, with_each_database};
    use crate::services::git_diffs::tests::git;
    use crate::services::git_worktrees::tests::init_repository;
    use crate::services::tmux::tests::{TestServer, tmux_installed};
    use crate::services::web_server::{InProcess, OnlineRequests, WebServer};
    use crate::sync::SyncError;
    use crate::sync::tests::{device_of, user_with_token};

    /// The server in this process with the routes a device reads
    /// repositories and projects at, as the web server answers them.
    struct ServerWithProjectRoutes(Deployment);

    #[async_trait]
    impl OnlineRequests for ServerWithProjectRoutes {
        async fn push(
            &self,
            token: &str,
            request: sync::PushRequest,
        ) -> Result<sync::PushResponse, SyncError> {
            OnlineRequests::push(&self.0, token, request).await
        }

        async fn get(&self, token: &str, path: &str) -> Result<Value, SyncError> {
            let server = &self.0;
            let user = users::get_by_token(server, token)
                .await
                .map_err(|_| SyncError::Unauthorized)?;
            let refused = |error: String| SyncError::Refused(error);
            let id = |part: &str| {
                Uuid::parse_str(part).map_err(|error| SyncError::Malformed(error.to_string()))
            };
            let (route, query) = path.split_once('?').unwrap_or((path, ""));
            let community_id = query.strip_prefix("community_id=").unwrap_or_default();
            let parts: Vec<&str> = route.trim_start_matches('/').split('/').collect();
            let answer = match parts.as_slice() {
                ["api", "repositories"] => serde_json::to_value(
                    repositories::list(server, &user, id(community_id)?)
                        .await
                        .map_err(|error| refused(error.to_string()))?,
                ),
                ["api", "projects"] => serde_json::to_value(
                    list(server, &user, id(community_id)?)
                        .await
                        .map_err(|error| refused(error.to_string()))?,
                ),
                ["api", "projects", project_id] => serde_json::to_value(
                    get(server, &user, id(project_id)?)
                        .await
                        .map_err(|error| refused(error.to_string()))?,
                ),
                _ => return Err(SyncError::Transport(format!("no route {path}"))),
            };
            answer.map_err(|error| SyncError::Malformed(error.to_string()))
        }
    }

    fn server(database: Database) -> Deployment {
        Deployment::new(database, Role::Server)
    }

    /// The community's settings listing the folder its repositories are in.
    async fn list_repositories_in(
        deployment: &Deployment,
        user: &User,
        community_id: Uuid,
        folder: &Path,
    ) {
        let settings = CommunitySettings {
            projects_repository_directories: vec![folder.display().to_string()],
            ..CommunitySettings::default()
        };
        let settings = serde_json::to_value(settings).expect("as JSON");
        communities::update_settings(deployment, user, community_id, &settings)
            .await
            .expect("the settings");
    }

    fn new_project(community_id: Uuid, repository: &Path) -> ProjectNew {
        ProjectNew {
            community_id,
            name: "Sign-in providers".to_string(),
            repository_path: repository.display().to_string(),
            branch: String::new(),
            base_branch: "main".to_string(),
            artifacts_directory: String::new(),
        }
    }

    #[test]
    fn projects_branch_from_name() {
        assert_eq!(branch_from_name("Sign-in providers!"), "sign-in-providers");
        assert_eq!(branch_from_name("  Push on   finish "), "push-on-finish");
    }

    #[tokio::test]
    async fn projects_create_makes_the_worktree_and_lists_it() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let repository = init_repository(folder.path(), "arc").await;
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let community = personal(&deployment, &alice).await;
            list_repositories_in(&deployment, &alice, community, folder.path()).await;

            let project = create(&deployment, &alice, &new_project(community, &repository))
                .await
                .expect("a project");

            assert_eq!(project.branch, "sign-in-providers");
            let worktree = repository.join(".worktrees/sign-in-providers");
            assert_eq!(project.worktree_path, worktree.display().to_string());
            assert!(worktree.join("README.md").exists());
            assert_eq!(
                project.artifacts_directory,
                repository
                    .join("artifacts/sign-in-providers")
                    .display()
                    .to_string()
            );
            let listed = list(&deployment, &alice, community).await.expect("listed");
            assert_eq!(listed, std::slice::from_ref(&project));
            assert_eq!(
                get(&deployment, &alice, project.id).await.expect("shown"),
                project
            );
        })
        .await;
    }

    #[tokio::test]
    async fn projects_create_refuses_an_unlisted_repository_and_a_stranger() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let listed = tempfile::tempdir().expect("another folder");
            let repository = init_repository(folder.path(), "arc").await;
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let bob = user(&deployment, "bob@example.com").await;
            let community = personal(&deployment, &alice).await;
            list_repositories_in(&deployment, &alice, community, listed.path()).await;

            let unlisted = create(&deployment, &alice, &new_project(community, &repository)).await;
            assert!(matches!(unlisted, Err(ProjectError::RepositoryUnknown)));
            let stranger = create(&deployment, &bob, &new_project(community, &repository)).await;
            assert!(matches!(stranger, Err(ProjectError::NotAMember)));
            assert!(!repository.join(".worktrees").exists());
        })
        .await;
    }

    #[tokio::test]
    async fn projects_create_answers_what_git_said() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let repository = init_repository(folder.path(), "arc").await;
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let community = personal(&deployment, &alice).await;
            list_repositories_in(&deployment, &alice, community, folder.path()).await;

            let from_nowhere = ProjectNew {
                base_branch: "nowhere".to_string(),
                ..new_project(community, &repository)
            };
            let error = create(&deployment, &alice, &from_nowhere)
                .await
                .expect_err("no such base branch");
            assert!(matches!(error, ProjectError::Worktree(_)));
            assert!(error.to_string().contains("nowhere"));
            let listed = list(&deployment, &alice, community).await.expect("listed");
            assert!(listed.is_empty());
        })
        .await;
    }

    #[tokio::test]
    async fn projects_and_repositories_on_a_device_are_asked_of_the_server() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let repository = init_repository(folder.path(), "arc").await;
            let server = server(database);
            let (alice, token) = user_with_token(&server, "alice@example.com").await;
            let community = personal(&server, &alice).await;
            list_repositories_in(&server, &alice, community, folder.path()).await;
            let device = device_of(&alice, &token)
                .await
                .with_web_server(WebServer::new(ServerWithProjectRoutes(server.clone())));
            sync::run(&device, &InProcess { server: &server })
                .await
                .expect("a sync");

            let found = repositories::list(&device, &alice, community)
                .await
                .expect("asked of the server");
            assert_eq!(
                found,
                repositories::list(&server, &alice, community)
                    .await
                    .expect("listed")
            );
            let project = create(&device, &alice, &new_project(community, &repository))
                .await
                .expect("sent to the server");
            assert!(repository.join(".worktrees/sign-in-providers").exists());
            assert_eq!(
                list(&device, &alice, community).await.expect("listed"),
                std::slice::from_ref(&project)
            );
            assert_eq!(
                get(&device, &alice, project.id).await.expect("shown"),
                project
            );
            assert_eq!(sync::status(&device).await.expect("status").pending, 0);

            sync::set_offline(&device, true).await.expect("offline");
            let error = repositories::list(&device, &alice, community)
                .await
                .expect_err("offline");
            assert!(matches!(
                error,
                repositories::RepositoryError::OnlineRead(OnlineReadError::NotConnected)
            ));
        })
        .await;
    }

    /// Writes the file in the directory and commits it there.
    async fn commit_file(directory: &Path, name: &str) {
        std::fs::write(directory.join(name), name).expect("the file is written");
        git(directory, &["add", name]).await;
        git(directory, &["commit", "-q", "-m", name]).await;
    }

    #[tokio::test]
    async fn projects_merge_fast_forwards_the_base_and_stops_the_agents() {
        if !tmux_installed().await {
            return;
        }
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let terminals = TestServer::start("projects-merge");
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let settings = test_settings(&terminals);
            let new = new_agent("first", AgentProgram::Claude);
            let agent = agents::create_with(
                &deployment,
                &alice,
                project.id,
                &new,
                Some(settings.clone()),
            )
            .await
            .expect("an agent");
            let worktree = Path::new(&project.worktree_path);
            commit_file(worktree, "feature.txt").await;
            std::fs::write(worktree.join("dirty.txt"), "").expect("written");

            let dirty = finish_with(
                &deployment,
                &alice,
                project.id,
                ProjectStatus::Merged,
                Some(settings.clone()),
            )
            .await;
            assert!(matches!(dirty, Err(ProjectError::Worktree(_))));
            assert_eq!(
                terminals.tmux.has_session(&agent.terminal_session_id).await,
                Ok(true),
                "a refused merge stops nothing"
            );
            std::fs::remove_file(worktree.join("dirty.txt")).expect("removed");

            let merged = finish_with(
                &deployment,
                &alice,
                project.id,
                ProjectStatus::Merged,
                Some(settings.clone()),
            )
            .await
            .expect("merged");
            assert_eq!(merged.status, ProjectStatus::Merged);
            assert!(
                Path::new(&project.repository_path)
                    .join("feature.txt")
                    .exists()
            );
            assert!(!worktree.exists());
            assert_eq!(
                terminals.tmux.has_session(&agent.terminal_session_id).await,
                Ok(false)
            );
            let listed = agents::list(&deployment, &alice, project.id)
                .await
                .expect("listed");
            assert!(listed.is_empty());

            let again = finish_with(
                &deployment,
                &alice,
                project.id,
                ProjectStatus::Closed,
                Some(settings),
            )
            .await;
            assert!(matches!(again, Err(ProjectError::Invalid(_))));
        })
        .await;
    }

    #[tokio::test]
    async fn projects_close_removes_the_worktree_and_keeps_the_branch() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let bob = user(&deployment, "bob@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let stranger = close(&deployment, &bob, project.id).await;
            assert!(matches!(stranger, Err(ProjectError::NotFound { .. })));

            let closed = close(&deployment, &alice, project.id)
                .await
                .expect("closed");
            assert_eq!(closed.status, ProjectStatus::Closed);
            assert!(!Path::new(&project.worktree_path).exists());
            let repository = Path::new(&project.repository_path);
            let branches = git(repository, &["branch", "--list", &project.branch]).await;
            assert!(!branches.trim().is_empty(), "the branch is kept");
            assert_eq!(
                get(&deployment, &alice, project.id).await.expect("shown"),
                closed
            );
        })
        .await;
    }

    #[tokio::test]
    async fn projects_close_of_a_worktree_removed_outside_arc_prunes_it() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let deployment = server(database);
            let alice = user(&deployment, "alice@example.com").await;
            let project = project_in(&deployment, &alice, folder.path()).await;
            let repository = Path::new(&project.repository_path);
            let listed_branch = format!("branch refs/heads/{}", project.branch);
            let worktrees = git(repository, &["worktree", "list", "--porcelain"]).await;
            assert!(worktrees.contains(&listed_branch), "listed at first");
            std::fs::remove_dir_all(&project.worktree_path).expect("removed");

            let closed = close(&deployment, &alice, project.id)
                .await
                .expect("closed");
            assert_eq!(closed.status, ProjectStatus::Closed);
            let worktrees = git(repository, &["worktree", "list", "--porcelain"]).await;
            assert!(!worktrees.contains(&listed_branch), "pruned");
            let branches = git(repository, &["branch", "--list", &project.branch]).await;
            assert!(!branches.trim().is_empty(), "the branch is kept");
        })
        .await;
    }
}
