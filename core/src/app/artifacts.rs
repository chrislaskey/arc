//! A project's artifacts: the files in its artifacts directory, on the
//! server's disk, which agents make for the person to look at. `list`
//! gives every file, newest first, and `get` one, with its text or its
//! Markdown as HTML. Hidden files and folders are left out, and
//! symlinks aren't followed. A device asks the server. See
//! `docs/suggestions/arc-artifacts.md`.

use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::app::projects::{self, ProjectError};
use crate::app::users::UserError;
use crate::data::app_users::User;
use crate::deployment::Deployment;
use crate::services::agents::markdown_html;
use crate::sync::online_reads::{self, OnlineReadError};

/// The most files `list` gives.
const MAX_FILES: usize = 5_000;
/// The largest file whose text `get` gives.
const MAX_TEXT_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Error)]
pub enum ArtifactError {
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    OnlineRead(#[from] OnlineReadError),
    #[error(transparent)]
    User(#[from] UserError),
    #[error("no artifact {path}")]
    NotFound { path: String },
    #[error("the path {path} is not inside the artifacts directory")]
    PathRefused { path: String },
    #[error("the artifacts could not be read: {0}")]
    Read(String),
}

/// What a file is, from its extension, which says how a page shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
    Image,
    Html,
    Markdown,
    Text,
    Pdf,
    Video,
    Audio,
    Other,
}

/// A file in the artifacts directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactFile {
    /// From the artifacts directory, with `/` between folders.
    pub path: String,
    pub size: u64,
    pub modified_at: DateTime<Utc>,
    pub kind: ArtifactKind,
}

/// A project's artifacts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactsList {
    pub directory: String,
    /// Newest first.
    pub files: Vec<ArtifactFile>,
    /// Whether files were left out, past `MAX_FILES`.
    pub truncated: bool,
}

/// One artifact, with what a page shows of it beside its link.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artifact {
    pub file: ArtifactFile,
    pub content: ArtifactContent,
}

/// The text of a Markdown or text artifact. The other kinds are shown
/// from their link.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ArtifactContent {
    /// Shown from its link.
    Linked,
    Text {
        text: String,
    },
    /// Raw HTML in the Markdown is left out.
    Markdown {
        html: String,
    },
    /// Larger than `MAX_TEXT_BYTES`.
    TooLarge,
    /// Not UTF-8.
    NotText,
}

/// The project's artifacts, newest first.
pub async fn list(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
) -> Result<ArtifactsList, ArtifactError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!("/api/projects/{project_id}/artifacts");
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let project = projects::get(deployment, user, project_id).await?;
    let directory = PathBuf::from(&project.artifacts_directory);
    let (files, truncated) = tokio::task::spawn_blocking(move || list_in(&directory))
        .await
        .map_err(|error| ArtifactError::Read(error.to_string()))??;
    Ok(ArtifactsList {
        directory: project.artifacts_directory,
        files,
        truncated,
    })
}

/// One of the project's artifacts, by its path from the directory.
pub async fn get(
    deployment: &Deployment,
    user: &User,
    project_id: Uuid,
    path: &str,
) -> Result<Artifact, ArtifactError> {
    if projects::asks_the_server(deployment).await? {
        let path = format!(
            "/api/projects/{project_id}/artifacts/{}",
            encoded_segments(path)
        );
        return Ok(online_reads::get(deployment, &path).await?);
    }
    let project = projects::get(deployment, user, project_id).await?;
    let directory = PathBuf::from(&project.artifacts_directory);
    let path = path.to_string();
    tokio::task::spawn_blocking(move || get_in(&directory, &path))
        .await
        .map_err(|error| ArtifactError::Read(error.to_string()))?
}

/// The file at `path` inside `directory`, refused when it isn't there:
/// a path with `..`, an absolute one, a hidden part, or one through a
/// symlink that leads out of the directory.
pub(crate) fn file_in(directory: &Path, path: &str) -> Result<PathBuf, ArtifactError> {
    let refused = || ArtifactError::PathRefused {
        path: path.to_string(),
    };
    let relative = Path::new(path);
    let plain = relative.components().all(|component| match component {
        Component::Normal(part) => !part.to_string_lossy().starts_with('.'),
        _ => false,
    });
    if path.is_empty() || !plain {
        return Err(refused());
    }
    let missing = || ArtifactError::NotFound {
        path: path.to_string(),
    };
    let directory = directory.canonicalize().map_err(|_| missing())?;
    let file = directory
        .join(relative)
        .canonicalize()
        .map_err(|_| missing())?;
    if !file.starts_with(&directory) {
        return Err(refused());
    }
    if !file.is_file() {
        return Err(missing());
    }
    Ok(file)
}

fn get_in(directory: &Path, path: &str) -> Result<Artifact, ArtifactError> {
    let file = file_in(directory, path)?;
    let metadata =
        std::fs::metadata(&file).map_err(|error| ArtifactError::Read(error.to_string()))?;
    let artifact_file = artifact_file(path.to_string(), &metadata);
    let content = match artifact_file.kind {
        ArtifactKind::Markdown | ArtifactKind::Text if metadata.len() > MAX_TEXT_BYTES => {
            ArtifactContent::TooLarge
        }
        ArtifactKind::Markdown | ArtifactKind::Text => {
            let bytes =
                std::fs::read(&file).map_err(|error| ArtifactError::Read(error.to_string()))?;
            match (String::from_utf8(bytes), artifact_file.kind) {
                (Err(_), _) => ArtifactContent::NotText,
                (Ok(text), ArtifactKind::Markdown) => ArtifactContent::Markdown {
                    html: markdown_html::render_markdown_html(&text),
                },
                (Ok(text), _) => ArtifactContent::Text { text },
            }
        }
        _ => ArtifactContent::Linked,
    };
    Ok(Artifact {
        file: artifact_file,
        content,
    })
}

/// Every file under `directory`, newest first, and whether some were
/// left out. A missing directory has none.
fn list_in(directory: &Path) -> Result<(Vec<ArtifactFile>, bool), ArtifactError> {
    let mut files = Vec::new();
    let mut truncated = false;
    let mut folders = vec![(directory.to_path_buf(), String::new())];
    while let Some((folder, prefix)) = folders.pop() {
        let entries = match std::fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(ArtifactError::Read(format!(
                    "{}: {error}",
                    folder.display()
                )));
            }
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let path = format!("{prefix}{name}");
            if file_type.is_dir() {
                folders.push((entry.path(), format!("{path}/")));
            } else if file_type.is_file() {
                if files.len() == MAX_FILES {
                    truncated = true;
                    continue;
                }
                if let Ok(metadata) = entry.metadata() {
                    files.push(artifact_file(path, &metadata));
                }
            }
        }
    }
    files.sort_by(|a, b| {
        b.modified_at
            .cmp(&a.modified_at)
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok((files, truncated))
}

fn artifact_file(path: String, metadata: &std::fs::Metadata) -> ArtifactFile {
    let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    ArtifactFile {
        kind: kind_of(&path),
        path,
        size: metadata.len(),
        modified_at: DateTime::<Utc>::from(modified),
    }
}

/// The kind of a file, from its extension.
fn kind_of(path: &str) -> ArtifactKind {
    let extension = Path::new(path)
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "avif" | "bmp" | "ico" => {
            ArtifactKind::Image
        }
        "html" | "htm" => ArtifactKind::Html,
        "md" | "markdown" => ArtifactKind::Markdown,
        "pdf" => ArtifactKind::Pdf,
        "mp4" | "webm" | "mov" | "m4v" => ArtifactKind::Video,
        "mp3" | "wav" | "ogg" | "m4a" | "flac" => ArtifactKind::Audio,
        "txt" | "log" | "json" | "jsonl" | "csv" | "tsv" | "yaml" | "yml" | "toml" | "xml"
        | "diff" | "patch" | "sql" | "sh" | "rs" | "ex" | "exs" | "heex" | "js" | "mjs" | "ts"
        | "jsx" | "tsx" | "svelte" | "css" | "py" | "rb" | "go" | "swift" | "kt" | "java" | "c"
        | "h" | "cpp" | "mermaid" | "mmd" | "dot" => ArtifactKind::Text,
        _ => ArtifactKind::Other,
    }
}

/// The path with each of its parts percent-encoded, for a URL.
pub(crate) fn encoded_segments(path: &str) -> String {
    path.split('/')
        .map(|segment| url::form_urlencoded::byte_serialize(segment.as_bytes()).collect::<String>())
        .map(|segment| segment.replace('+', "%20"))
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
        std::fs::write(path, text).expect("written");
    }

    #[test]
    fn artifacts_list_in_gives_every_file_but_hidden_ones() {
        let folder = tempfile::tempdir().expect("a folder");
        let directory = folder.path().join("artifacts");
        write(&directory.join("plan.md"), "# Plan");
        write(&directory.join("screens/sign-in.png"), "png");
        write(&directory.join(".hidden"), "no");
        write(&directory.join(".cache/page.html"), "no");

        let (files, truncated) = list_in(&directory).expect("listed");

        let mut paths: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
        paths.sort_unstable();
        assert_eq!(paths, ["plan.md", "screens/sign-in.png"]);
        assert!(!truncated);
        let image = files.iter().find(|file| file.path.ends_with(".png"));
        assert_eq!(image.map(|file| file.kind), Some(ArtifactKind::Image));
        assert_eq!(
            list_in(&folder.path().join("missing")).expect("listed").0,
            []
        );
    }

    #[test]
    fn artifacts_file_in_refuses_paths_out_of_the_directory() {
        let folder = tempfile::tempdir().expect("a folder");
        let directory = folder.path().join("artifacts");
        write(&directory.join("notes/plan.md"), "# Plan");
        write(&folder.path().join("secret.txt"), "secret");
        std::os::unix::fs::symlink(folder.path().join("secret.txt"), directory.join("link.txt"))
            .expect("linked");

        assert!(file_in(&directory, "notes/plan.md").is_ok());
        for refused in ["../secret.txt", "/etc/hosts", "link.txt", ".git/config", ""] {
            assert!(
                matches!(
                    file_in(&directory, refused),
                    Err(ArtifactError::PathRefused { .. })
                ),
                "{refused}"
            );
        }
        assert!(matches!(
            file_in(&directory, "notes/missing.md"),
            Err(ArtifactError::NotFound { .. })
        ));
    }

    #[test]
    fn artifacts_get_in_renders_markdown_and_reads_text() {
        let folder = tempfile::tempdir().expect("a folder");
        write(
            &folder.path().join("plan.md"),
            "Fix the **bug**<script>x</script>",
        );
        write(&folder.path().join("output.log"), "line one");
        write(&folder.path().join("page.html"), "<p>hi</p>");

        let markdown = get_in(folder.path(), "plan.md").expect("read");
        let ArtifactContent::Markdown { html } = markdown.content else {
            panic!("not Markdown: {markdown:?}");
        };
        assert!(
            html.contains("<strong>bug</strong>") && !html.contains("<script>"),
            "{html}"
        );
        assert_eq!(
            get_in(folder.path(), "output.log").expect("read").content,
            ArtifactContent::Text {
                text: "line one".to_string()
            }
        );
        let page = get_in(folder.path(), "page.html").expect("read");
        assert_eq!(page.file.kind, ArtifactKind::Html);
        assert_eq!(page.content, ArtifactContent::Linked);
    }

    #[test]
    fn artifacts_encoded_segments_keep_the_slashes() {
        assert_eq!(
            encoded_segments("screens/sign in #1.png"),
            "screens/sign%20in%20%231.png"
        );
    }
}
