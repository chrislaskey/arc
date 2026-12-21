//! Images pasted into an agent's prompt: saved on the server's machine
//! in the project's artifacts directory, in `prompt-images/`, which Arc
//! makes then, and named in the prompt by their path, for the agent to
//! read. From Code Reviewer's `save_prompt_image`; Arc writes no
//! `.gitignore`. A device asks the server.

use std::path::{Path, PathBuf};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::agents::{self, AgentError};
use crate::app::projects;
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};

/// The folder of the artifacts directory the images go in.
const PROMPT_IMAGES_FOLDER: &str = "prompt-images";
/// How many names a new image tries before giving up.
const MAX_NAME_ATTEMPTS: u32 = 100;

/// An image pasted into the prompt form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptImageNew {
    /// Like `image/png`.
    pub media_type: String,
    pub data_base64: String,
}

/// Where the image was saved, to name in the prompt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptImage {
    pub path: String,
}

/// Saves the image in the agent's project's artifacts directory, on the
/// server.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    agent_id: Uuid,
    new: &PromptImageNew,
) -> Result<PromptImage, AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    let agent = agents::get(deployment, user, agent_id).await?;
    let project = projects::get(deployment, user, agent.project_id)
        .await
        .map_err(|_| AgentError::ProjectNotFound)?;
    let bytes = BASE64_STANDARD
        .decode(&new.data_base64)
        .map_err(|error| AgentError::Image(format!("the image isn't valid base64: {error}")))?;
    let path = save(
        Path::new(&project.artifacts_directory),
        &new.media_type,
        &bytes,
    )
    .await?;
    Ok(PromptImage {
        path: path.display().to_string(),
    })
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    agent_id: Uuid,
    new: &PromptImageNew,
) -> Result<PromptImage, AgentError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let body = serde_json::to_value(new)?;
    let path = format!("/api/agents/{agent_id}/prompt_images");
    let answer = server
        .json(reqwest::Method::POST, &token, &path, Some(&body))
        .await
        .map_err(|error| AgentError::Rejected(error.to_string()))?;
    Ok(serde_json::from_value(answer)?)
}

/// Writes the image to a new file in `<artifacts>/prompt-images/`, named
/// for the time.
async fn save(artifacts: &Path, media_type: &str, bytes: &[u8]) -> Result<PathBuf, AgentError> {
    let extension = extension_of(media_type)?;
    let directory = artifacts.join(PROMPT_IMAGES_FOLDER);
    tokio::fs::create_dir_all(&directory)
        .await
        .map_err(|error| {
            AgentError::Image(format!("could not create {}: {error}", directory.display()))
        })?;
    let stem = format!("image-{}", chrono::Local::now().format("%Y%m%d-%H%M%S-%3f"));
    for attempt in 1..=MAX_NAME_ATTEMPTS {
        let file_name = match attempt {
            1 => format!("{stem}.{extension}"),
            _ => format!("{stem}-{attempt}.{extension}"),
        };
        let path = directory.join(file_name);
        match write_new_file(&path, bytes).await {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(AgentError::Image(format!(
                    "could not save {}: {error}",
                    path.display()
                )));
            }
        }
    }
    Err(AgentError::Image(format!(
        "could not find a free name for an image in {}",
        directory.display()
    )))
}

fn extension_of(media_type: &str) -> Result<&'static str, AgentError> {
    match media_type {
        "image/png" => Ok("png"),
        "image/jpeg" => Ok("jpg"),
        "image/gif" => Ok("gif"),
        "image/webp" => Ok("webp"),
        _ => Err(AgentError::Image(format!(
            "can't attach a {media_type} image: only PNG, JPEG, GIF and WebP are supported"
        ))),
    }
}

async fn write_new_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use tokio::io::AsyncWriteExt;
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .await?;
    file.write_all(bytes).await?;
    file.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn agents_prompt_images_save_makes_the_folder_and_new_names() {
        let folder = tempfile::tempdir().expect("a folder");
        let artifacts = folder.path().join("artifacts/sign-in-providers");

        let first = save(&artifacts, "image/png", b"one").await.expect("saved");
        let second = save(&artifacts, "image/png", b"two").await.expect("saved");

        assert!(first.starts_with(artifacts.join("prompt-images")));
        assert_ne!(first, second);
        assert_eq!(std::fs::read(&second).expect("read"), b"two");
        assert!(!artifacts.join(".gitignore").exists());
        let refused = save(&artifacts, "image/svg+xml", b"<svg/>").await;
        assert!(matches!(refused, Err(AgentError::Image(_))));
    }
}
