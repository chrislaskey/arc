//! Files pasted, dropped or attached in a prompt to the Quick Agent:
//! saved on the server's machine in its files directory, by default
//! `~/.arc/quick-agent`, as a project agent's are saved in its project's
//! artifacts directory, see `agents_prompt_files`: an image in
//! `prompt-images/`, any other file in `prompt-files/`. A device asks
//! the server.

use std::path::Path;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;

use crate::app::agents::AgentError;
use crate::app::agents_prompt_files::{self, PromptFile, PromptFileNew};
use crate::app::quick_agent;
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};

/// Saves the file in its files directory, on the server.
pub async fn create(
    deployment: &Deployment,
    _user: &User,
    new: &PromptFileNew,
) -> Result<PromptFile, AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    let settings = quick_agent::settings_get(deployment).await?;
    create_in(&quick_agent::expanded(&settings.files_directory), new).await
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    new: &PromptFileNew,
) -> Result<PromptFile, AgentError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let body = serde_json::to_value(new)?;
    let answer = server
        .json(
            reqwest::Method::POST,
            &token,
            "/api/quick_agent/prompt_files",
            Some(&body),
        )
        .await
        .map_err(|error| AgentError::Rejected(error.to_string()))?;
    Ok(serde_json::from_value(answer)?)
}

async fn create_in(directory: &Path, new: &PromptFileNew) -> Result<PromptFile, AgentError> {
    let bytes = BASE64_STANDARD
        .decode(&new.data_base64)
        .map_err(|error| AgentError::PromptFile(format!("the file isn't valid base64: {error}")))?;
    let path =
        agents_prompt_files::save(directory, &new.media_type, &new.file_name, &bytes).await?;
    Ok(PromptFile {
        path: path.display().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::posts::tests::user;
    use crate::app::quick_agent::QuickAgentCommand;
    use crate::app::quick_agent::tests::{settings_in, settings_saved};
    use crate::database::with_each_database;

    #[tokio::test]
    async fn quick_agent_prompt_files_create_saves_in_its_files_directory() {
        with_each_database(|database| async move {
            let folder = tempfile::tempdir().expect("a folder");
            let deployment = Deployment::new(database, Role::Server);
            let alice = user(&deployment, "alice@example.com").await;
            settings_saved(
                &deployment,
                &settings_in(folder.path(), QuickAgentCommand::Claude),
            )
            .await;
            let new = PromptFileNew {
                media_type: "image/png".to_string(),
                data_base64: BASE64_STANDARD.encode(b"png"),
                file_name: "shot.png".to_string(),
            };
            let saved = create(&deployment, &alice, &new).await.expect("saved");
            let images = folder.path().join("files").join("prompt-images");
            assert!(
                saved.path.starts_with(&images.display().to_string()),
                "{}",
                saved.path
            );
            assert_eq!(std::fs::read(&saved.path).expect("read"), b"png");
        })
        .await;
    }
}
