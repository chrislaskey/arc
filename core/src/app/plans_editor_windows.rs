//! Open in vim: opens a file of a plan in vim, in a new Rex window (a
//! tab) on the server's machine, where the files are. The window goes in
//! the Rex session the server runs in, when it was started in one, else in
//! the session Rex picks. After an edit, Reload shows it. A device asks the
//! server. See `docs/suggestions/arc-plans.md`.

use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::artifacts::{self, ArtifactError};
use crate::app::plans::{self, PlanError};
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};
use crate::services::rex::Rex;

/// The editor, as typed in the window.
const EDITOR: &str = "vim";
/// The variable Rex sets to the session of a terminal it opened.
const REX_SESSION_VARIABLE: &str = "REX_SESSION";

/// What Open in vim did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditorWindow {
    /// The file opened, from the plan's folder.
    pub path: String,
}

/// Opens the file at `path` of the plan `plan` in vim, in a new Rex
/// window on the server.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    plan: &str,
    path: &str,
) -> Result<EditorWindow, PlanError> {
    if deployment.role == Role::Device {
        return Err(PlanError::Editor("online_only".to_string()));
    }
    let directory = plans::directory_of(deployment, user, project_id, plan).await?;
    let rex = Rex::find()
        .ok_or_else(|| PlanError::Editor("Rex isn't installed on the server".to_string()))?;
    let session_id = std::env::var(REX_SESSION_VARIABLE).ok();
    create_with(&rex, session_id.as_deref(), &directory, path).await
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    project_id: Uuid,
    plan: &str,
    path: &str,
) -> Result<EditorWindow, PlanError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let url = format!(
        "/api/projects/{project_id}/plans/{}/editor_windows",
        artifacts::encoded_segments(plan)
    );
    let body = serde_json::json!({ "path": path });
    let answer = server
        .json(reqwest::Method::POST, &token, &url, Some(&body))
        .await
        .map_err(|error| PlanError::Editor(error.to_string()))?;
    serde_json::from_value(answer).map_err(|error| PlanError::Editor(error.to_string()))
}

/// Opens the file at `path` in the plan's folder `directory` in vim,
/// refused when it isn't in the folder.
async fn create_with(
    rex: &Rex,
    session_id: Option<&str>,
    directory: &Path,
    path: &str,
) -> Result<EditorWindow, PlanError> {
    let file = artifacts::file_in(directory, path).map_err(|error| match error {
        ArtifactError::PathRefused { path } => PlanError::PathRefused { path },
        _ => PlanError::NotFound {
            path: path.to_string(),
        },
    })?;
    let label = file.file_name().map_or_else(
        || path.to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let command = [EDITOR.to_string(), file.to_string_lossy().into_owned()];
    let folder = file
        .parent()
        .unwrap_or(directory)
        .to_string_lossy()
        .into_owned();
    rex.create_window(session_id, &label, &folder, &command)
        .await
        .map_err(|error| PlanError::Editor(error.to_string()))?;
    Ok(EditorWindow {
        path: path.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::rex::tests::FakeRex;

    #[tokio::test]
    async fn plans_editor_windows_create_with_opens_vim_in_a_rex_window() {
        let fake = FakeRex::start();
        let folder = tempfile::tempdir().expect("a folder");
        let directory = folder.path().join("plans-in-arc");
        std::fs::create_dir_all(directory.join("questions")).expect("folders");
        std::fs::write(directory.join("questions/05.md"), "# Where").expect("written");
        let canonical = directory.canonicalize().expect("canonical");

        let opened = create_with(&fake.rex, Some("session-7"), &directory, "questions/05.md")
            .await
            .expect("opened");

        assert_eq!(opened.path, "questions/05.md");
        let file = canonical.join("questions/05.md");
        assert_eq!(
            fake.calls(),
            [format!(
                "--autostart=false --timeout 3s window new 05.md --cwd {} -s session-7 -- vim {}",
                canonical.join("questions").display(),
                file.display()
            )]
        );
        assert!(matches!(
            create_with(&fake.rex, None, &directory, "../secret.md").await,
            Err(PlanError::PathRefused { .. })
        ));
        assert!(matches!(
            create_with(&fake.rex, None, &directory, "questions/04.md").await,
            Err(PlanError::NotFound { .. })
        ));
        assert_eq!(fake.calls().len(), 1, "nothing opened for a refused path");
    }
}
