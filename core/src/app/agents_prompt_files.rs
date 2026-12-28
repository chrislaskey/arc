//! Files pasted, dropped or attached in an agent's prompt: saved on the
//! server's machine in the project's artifacts directory, which Arc
//! makes then, and named in the prompt by their path, for the agent to
//! read. An image goes in `prompt-images/`, named for the time, as in
//! Code Reviewer's `save_prompt_image`; any other file in
//! `prompt-files/`, under its own name. Arc writes no `.gitignore`. A
//! device asks the server.

use std::path::{Path, PathBuf};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::agents::{self, AgentError};
use crate::app::projects;
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};

/// The folder of the artifacts directory images go in.
const PROMPT_IMAGES_FOLDER: &str = "prompt-images";
/// The folder of the artifacts directory other files go in.
const PROMPT_FILES_FOLDER: &str = "prompt-files";
/// How many names a new file tries before giving up.
const MAX_NAME_ATTEMPTS: u32 = 100;
/// The largest request the route takes: a file of about 37 MB, as
/// base64 in JSON.
pub const MAX_REQUEST_BYTES: usize = 50 * 1024 * 1024;

/// A file pasted, dropped or attached in the prompt form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptFileNew {
    /// Like `image/png`; blank when the browser didn't know it.
    #[serde(default)]
    pub media_type: String,
    pub data_base64: String,
    /// The file's own name, kept for a file that isn't an image.
    #[serde(default)]
    pub file_name: String,
}

/// Where the file was saved, to name in the prompt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptFile {
    pub path: String,
}

/// Saves the file in the agent's project's artifacts directory, on the
/// server.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    agent_id: Uuid,
    new: &PromptFileNew,
) -> Result<PromptFile, AgentError> {
    if deployment.role == Role::Device {
        return Err(AgentError::Rejected("online_only".to_string()));
    }
    let agent = agents::get(deployment, user, agent_id).await?;
    let project = projects::get(deployment, user, agent.project_id)
        .await
        .map_err(|_| AgentError::ProjectNotFound)?;
    let bytes = BASE64_STANDARD
        .decode(&new.data_base64)
        .map_err(|error| AgentError::PromptFile(format!("the file isn't valid base64: {error}")))?;
    let path = save(
        Path::new(&project.artifacts_directory),
        &new.media_type,
        &new.file_name,
        &bytes,
    )
    .await?;
    Ok(PromptFile {
        path: path.display().to_string(),
    })
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    agent_id: Uuid,
    new: &PromptFileNew,
) -> Result<PromptFile, AgentError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let body = serde_json::to_value(new)?;
    let path = format!("/api/agents/{agent_id}/prompt_files");
    let answer = server
        .json(reqwest::Method::POST, &token, &path, Some(&body))
        .await
        .map_err(|error| AgentError::Rejected(error.to_string()))?;
    Ok(serde_json::from_value(answer)?)
}

/// Writes the file to a new file: an image in
/// `<artifacts>/prompt-images/`, named for the time, any other file in
/// `<artifacts>/prompt-files/` under its own name, numbered when taken.
pub(crate) async fn save(
    artifacts: &Path,
    media_type: &str,
    file_name: &str,
    bytes: &[u8],
) -> Result<PathBuf, AgentError> {
    let (folder, stem, extension) = match image_extension_of(media_type) {
        Some(extension) => (
            PROMPT_IMAGES_FOLDER,
            format!("image-{}", chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")),
            extension.to_string(),
        ),
        None => {
            let (stem, extension) = stem_and_extension_of(file_name);
            (PROMPT_FILES_FOLDER, stem, extension)
        }
    };
    let directory = artifacts.join(folder);
    tokio::fs::create_dir_all(&directory)
        .await
        .map_err(|error| {
            AgentError::PromptFile(format!("could not create {}: {error}", directory.display()))
        })?;
    let dot = if extension.is_empty() { "" } else { "." };
    for attempt in 1..=MAX_NAME_ATTEMPTS {
        let file_name = match attempt {
            1 => format!("{stem}{dot}{extension}"),
            _ => format!("{stem}-{attempt}{dot}{extension}"),
        };
        let path = directory.join(file_name);
        match write_new_file(&path, bytes).await {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(AgentError::PromptFile(format!(
                    "could not save {}: {error}",
                    path.display()
                )));
            }
        }
    }
    Err(AgentError::PromptFile(format!(
        "could not find a free name for a file in {}",
        directory.display()
    )))
}

/// The extension of an image an agent can read, by its media type.
fn image_extension_of(media_type: &str) -> Option<&'static str> {
    match media_type {
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpg"),
        "image/gif" => Some("gif"),
        "image/webp" => Some("webp"),
        _ => None,
    }
}

/// A file's name as it is saved, split at its extension: its last part
/// alone, with letters, digits, `.`, `-` and `_` kept and the rest made
/// `-`, never starting with a dot. A blank name is `file`.
fn stem_and_extension_of(file_name: &str) -> (String, String) {
    let last_part = file_name.rsplit(['/', '\\']).next().unwrap_or_default();
    let cleaned: String = last_part
        .chars()
        .map(|character| match character {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '-' | '_' => character,
            _ => '-',
        })
        .collect();
    let cleaned = cleaned.trim_start_matches('.');
    let (stem, extension) = match cleaned.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, extension),
        _ => (cleaned, ""),
    };
    let stem = if stem.is_empty() { "file" } else { stem };
    (stem.to_string(), extension.to_lowercase())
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
    async fn agents_prompt_files_save_makes_the_folder_and_new_names() {
        let folder = tempfile::tempdir().expect("a folder");
        let artifacts = folder.path().join("artifacts/sign-in-providers");

        let first = save(&artifacts, "image/png", "image.png", b"one")
            .await
            .expect("saved");
        let second = save(&artifacts, "image/png", "image.png", b"two")
            .await
            .expect("saved");

        assert!(first.starts_with(artifacts.join("prompt-images")));
        assert_ne!(first, second);
        assert_eq!(std::fs::read(&second).expect("read"), b"two");
        assert!(!artifacts.join(".gitignore").exists());
    }

    #[tokio::test]
    async fn agents_prompt_files_save_keeps_a_files_own_name() {
        let folder = tempfile::tempdir().expect("a folder");
        let files = folder.path().join("prompt-files");

        let notes = save(folder.path(), "application/pdf", "Notes.PDF", b"one").await;
        let again = save(folder.path(), "application/pdf", "Notes.PDF", b"two").await;
        let svg = save(folder.path(), "image/svg+xml", "../logo.svg", b"<svg/>").await;
        let blank = save(folder.path(), "", "", b"three").await;

        assert_eq!(notes.expect("saved"), files.join("Notes.pdf"));
        assert_eq!(again.expect("saved"), files.join("Notes-2.pdf"));
        assert_eq!(svg.expect("saved"), files.join("logo.svg"));
        assert_eq!(blank.expect("saved"), files.join("file"));
    }

    #[test]
    fn agents_prompt_files_stem_and_extension_of() {
        let split = |name: &str| stem_and_extension_of(name);
        assert_eq!(split("plan v2.md"), ("plan-v2".into(), "md".into()));
        assert_eq!(split(".env"), ("env".into(), String::new()));
        assert_eq!(
            split("C:\\Users\\a\\report.tar.gz"),
            ("report.tar".into(), "gz".into())
        );
        assert_eq!(split("Makefile"), ("Makefile".into(), String::new()));
    }
}
