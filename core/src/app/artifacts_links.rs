//! Links to a project's artifacts: a random token, kept in the server's
//! memory, that opens one project's artifacts directory for 12 hours.
//! The server serves the files at `/api/artifacts_links/<token>/<path>`.
//! An `<img>`, an `<iframe>` and the system browser can't send the
//! bearer token, so the token in the path takes its place. Asking again
//! gives the same token while an hour of it is left. Tokens are lost
//! when the server restarts. See `docs/suggestions/arc-artifacts.md`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::artifacts::{self, ArtifactError};
use crate::app::projects;
use crate::data::app_users::User;
use crate::deployment::{Deployment, Role};
use crate::helpers::random;

/// How long a link opens the files.
const LINK_HOURS: i64 = 12;
/// A link with less left than this is replaced by a new one.
const LINK_REUSED_HOURS: i64 = 1;
/// Where the server serves the files, before the token.
pub const LINKS_PATH: &str = "/api/artifacts_links";

/// A link to a project's artifacts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactsLink {
    /// The files' URL path, ending in `/`: a file's link is this, then
    /// its path, see `artifacts::encoded_segments`. A device's command
    /// puts the server's address before it.
    pub url: String,
    pub expires_at: DateTime<Utc>,
}

/// The links the server has given, by token.
#[derive(Debug, Default)]
pub struct ArtifactsLinks {
    links: Mutex<HashMap<String, KeptLink>>,
}

#[derive(Clone, Debug)]
struct KeptLink {
    user_id: Uuid,
    project_id: Uuid,
    directory: PathBuf,
    expires_at: DateTime<Utc>,
}

impl ArtifactsLinks {
    /// The user's link to the project's directory: the one given before
    /// while it has an hour left, else a new one. Drops the expired.
    fn link_for(&self, user_id: Uuid, project_id: Uuid, directory: &Path) -> ArtifactsLink {
        let now = Utc::now();
        let mut links = self
            .links
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        links.retain(|_, link| link.expires_at > now);
        let reused = links.iter().find(|(_, link)| {
            link.user_id == user_id
                && link.project_id == project_id
                && link.directory == directory
                && link.expires_at - now > Duration::hours(LINK_REUSED_HOURS)
        });
        if let Some((token, link)) = reused {
            return ArtifactsLink {
                url: url_of(token),
                expires_at: link.expires_at,
            };
        }
        let token = random::hex(32);
        let expires_at = now + Duration::hours(LINK_HOURS);
        links.insert(
            token.clone(),
            KeptLink {
                user_id,
                project_id,
                directory: directory.to_path_buf(),
                expires_at,
            },
        );
        ArtifactsLink {
            url: url_of(&token),
            expires_at,
        }
    }

    /// The artifacts directory a live token opens.
    fn directory_of(&self, token: &str) -> Option<PathBuf> {
        let links = self
            .links
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        links
            .get(token)
            .filter(|link| link.expires_at > Utc::now())
            .map(|link| link.directory.clone())
    }
}

/// A link to the project's artifacts, made on the server.
pub async fn create(
    deployment: &Deployment,
    user: &User,
    links: &ArtifactsLinks,
    project_id: Uuid,
) -> Result<ArtifactsLink, ArtifactError> {
    if deployment.role == Role::Device {
        return Err(ArtifactError::Read(
            "links are made on the server".to_string(),
        ));
    }
    let project = projects::get(deployment, user, project_id).await?;
    Ok(links.link_for(user.id, project.id, Path::new(&project.artifacts_directory)))
}

/// `create`, asked of the server by the user signed in on this device.
#[cfg(feature = "sync-http")]
pub async fn create_on_device(
    deployment: &Deployment,
    server: &crate::services::web_server::Http,
    project_id: Uuid,
) -> Result<ArtifactsLink, ArtifactError> {
    let (_user, token) = crate::app::users::signed_in_with_token(deployment).await?;
    let path = format!("/api/projects/{project_id}/artifacts_links");
    let answer = server
        .json(reqwest::Method::POST, &token, &path, None)
        .await
        .map_err(|error| ArtifactError::Read(error.to_string()))?;
    serde_json::from_value(answer).map_err(|error| ArtifactError::Read(error.to_string()))
}

/// The file a link's token and path open, for the server to send.
pub fn file_of(links: &ArtifactsLinks, token: &str, path: &str) -> Result<PathBuf, ArtifactError> {
    let directory = links
        .directory_of(token)
        .ok_or_else(|| ArtifactError::NotFound {
            path: path.to_string(),
        })?;
    artifacts::file_in(&directory, path)
}

fn url_of(token: &str) -> String {
    format!("{LINKS_PATH}/{token}/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifacts_links_are_reused_and_open_one_directory() {
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::write(folder.path().join("plan.md"), "# Plan").expect("written");
        let links = ArtifactsLinks::default();
        let (alice, project) = (Uuid::now_v7(), Uuid::now_v7());

        let first = links.link_for(alice, project, folder.path());
        let again = links.link_for(alice, project, folder.path());
        let other = links.link_for(Uuid::now_v7(), project, folder.path());

        assert_eq!(first, again);
        assert_ne!(first.url, other.url);
        let token = first
            .url
            .trim_start_matches(&format!("{LINKS_PATH}/"))
            .trim_end_matches('/');
        assert_eq!(
            file_of(&links, token, "plan.md").expect("found"),
            folder
                .path()
                .canonicalize()
                .expect("a path")
                .join("plan.md")
        );
        assert!(matches!(
            file_of(&links, "not-a-token", "plan.md"),
            Err(ArtifactError::NotFound { .. })
        ));
        assert!(matches!(
            file_of(&links, token, "../plan.md"),
            Err(ArtifactError::PathRefused { .. })
        ));
    }

    #[test]
    fn artifacts_links_expire() {
        let links = ArtifactsLinks::default();
        let link = links.link_for(Uuid::now_v7(), Uuid::now_v7(), Path::new("/tmp"));
        let token = link
            .url
            .trim_start_matches(&format!("{LINKS_PATH}/"))
            .trim_end_matches('/')
            .to_string();
        if let Some(kept) = links.links.lock().expect("unlocked").get_mut(&token) {
            kept.expires_at = Utc::now() - Duration::seconds(1);
        }
        assert_eq!(links.directory_of(&token), None);
    }
}
