//! The GitHub CLI, `gh`, on the server's machine, signed in as the
//! person: a pull request's details, and the stack it is in. The stack
//! comes from the Stacks REST API, which `gh stack` calls itself, so the
//! `gh stack` extension isn't needed. See `app::pull_requests`.

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::process::Command;

use crate::services::login_shells;

/// The program when the login shell doesn't say where it is.
const PROGRAM: &str = "gh";
/// The fields `gh pr view --json` answers.
const PULL_REQUEST_FIELDS: &str =
    "number,title,url,state,headRefName,baseRefName,isCrossRepository";

#[derive(Debug, Error, PartialEq, Eq)]
pub enum GithubCliError {
    #[error(
        "the GitHub CLI, gh, could not run on the server: {0}. Install it and sign in with `gh auth login`"
    )]
    Missing(String),
    #[error("gh {0} failed: {1}")]
    Failed(&'static str, String),
    #[error("gh {0} answered what Arc can't read: {1}")]
    Malformed(&'static str, String),
}

/// Where a pull request stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullRequestState {
    Open,
    Closed,
    Merged,
}

/// A pull request, as `gh pr view` reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubPullRequest {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub state: PullRequestState,
    pub head_branch: String,
    pub base_branch: String,
    /// Whether its head branch is in a fork.
    pub cross_repository: bool,
}

/// A stack of pull requests, its numbers bottom to top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubStack {
    pub number: u64,
    pub pull_requests: Vec<u64>,
}

/// `gh`, at the path the server's login shell finds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GithubCli {
    program: String,
}

impl GithubCli {
    /// `gh` at the given path, as tests run a fake one.
    pub fn new(program: impl Into<String>) -> GithubCli {
        GithubCli {
            program: program.into(),
        }
    }

    /// `gh` where the person's login shell finds it, else on the PATH.
    pub async fn detected() -> GithubCli {
        let shell = login_shells::detect().await;
        let found = login_shells::command_path(&shell, PROGRAM).await;
        GithubCli::new(found.unwrap_or_else(|| PROGRAM.to_string()))
    }

    /// Whether gh runs and answers `gh --version`.
    pub async fn installed(&self) -> bool {
        matches!(self.run(&["--version"]).await, Ok(Ok(_)))
    }

    /// The pull request `number` of the repository `owner/name`.
    pub async fn pull_request(
        &self,
        owner: &str,
        name: &str,
        number: u64,
    ) -> Result<GithubPullRequest, GithubCliError> {
        let repository = format!("{owner}/{name}");
        let number = number.to_string();
        let args = [
            "pr",
            "view",
            &number,
            "--repo",
            &repository,
            "--json",
            PULL_REQUEST_FIELDS,
        ];
        let output = self
            .run(&args)
            .await?
            .map_err(|stderr| GithubCliError::Failed("pr view", stderr))?;
        pull_request_from(&output)
    }

    /// The stack the pull request is in, if any. A repository that has no
    /// stacked pull requests answers 404, which is no stack.
    pub async fn stack_of(
        &self,
        owner: &str,
        name: &str,
        number: u64,
    ) -> Result<Option<GithubStack>, GithubCliError> {
        let path = format!("repos/{owner}/{name}/stacks?pull_request={number}");
        match self.run(&["api", &path]).await? {
            Ok(output) => stack_from(&output),
            Err(stderr) if stderr.contains("HTTP 404") => Ok(None),
            Err(stderr) => Err(GithubCliError::Failed("api stacks", stderr)),
        }
    }

    /// Runs gh: its output when it succeeds, else what it said on stderr;
    /// an error when it could not run at all.
    async fn run(&self, args: &[&str]) -> Result<Result<String, String>, GithubCliError> {
        let output = Command::new(&self.program)
            .args(args)
            .env("GH_PROMPT_DISABLED", "1")
            .env("NO_COLOR", "1")
            .kill_on_drop(true)
            .output()
            .await
            .map_err(|error| GithubCliError::Missing(error.to_string()))?;
        if output.status.success() {
            Ok(Ok(String::from_utf8_lossy(&output.stdout).into_owned()))
        } else {
            Ok(Err(String::from_utf8_lossy(&output.stderr)
                .trim()
                .to_string()))
        }
    }
}

/// `gh pr view --json`'s answer.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullRequestAnswer {
    number: u64,
    title: String,
    url: String,
    state: String,
    head_ref_name: String,
    base_ref_name: String,
    is_cross_repository: bool,
}

fn pull_request_from(output: &str) -> Result<GithubPullRequest, GithubCliError> {
    let malformed = |error: String| GithubCliError::Malformed("pr view", error);
    let answer: PullRequestAnswer =
        serde_json::from_str(output).map_err(|error| malformed(error.to_string()))?;
    let state = match answer.state.as_str() {
        "OPEN" => PullRequestState::Open,
        "CLOSED" => PullRequestState::Closed,
        "MERGED" => PullRequestState::Merged,
        other => return Err(malformed(format!("the state {other}"))),
    };
    Ok(GithubPullRequest {
        number: answer.number,
        title: answer.title,
        url: answer.url,
        state,
        head_branch: answer.head_ref_name,
        base_branch: answer.base_ref_name,
        cross_repository: answer.is_cross_repository,
    })
}

/// One stack in the Stacks REST API's list.
#[derive(Deserialize)]
struct StackAnswer {
    number: u64,
    pull_requests: Vec<StackPullRequestAnswer>,
}

#[derive(Deserialize)]
struct StackPullRequestAnswer {
    number: u64,
}

fn stack_from(output: &str) -> Result<Option<GithubStack>, GithubCliError> {
    let stacks: Vec<StackAnswer> = serde_json::from_str(output)
        .map_err(|error| GithubCliError::Malformed("api stacks", error.to_string()))?;
    Ok(stacks.into_iter().next().map(|stack| GithubStack {
        number: stack.number,
        pull_requests: stack
            .pull_requests
            .into_iter()
            .map(|pull_request| pull_request.number)
            .collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_cli_pull_request_from_pr_view() {
        let output = r#"{"baseRefName":"main","headRefName":"sign-in","isCrossRepository":false,
            "number":12,"state":"OPEN","title":"Sign in","url":"https://github.com/o/r/pull/12"}"#;
        assert_eq!(
            pull_request_from(output),
            Ok(GithubPullRequest {
                number: 12,
                title: "Sign in".to_string(),
                url: "https://github.com/o/r/pull/12".to_string(),
                state: PullRequestState::Open,
                head_branch: "sign-in".to_string(),
                base_branch: "main".to_string(),
                cross_repository: false,
            })
        );
        assert!(matches!(
            pull_request_from("not json"),
            Err(GithubCliError::Malformed(..))
        ));
    }

    #[test]
    fn github_cli_stack_from_the_stacks_api() {
        let output = r#"[{"id":7,"number":3,"open":true,"base":{"ref":"main"},
            "pull_requests":[{"number":10,"state":"open","head":{"ref":"a","sha":"1"}},
                             {"number":11,"state":"open","head":{"ref":"b","sha":"2"}}]}]"#;
        assert_eq!(
            stack_from(output),
            Ok(Some(GithubStack {
                number: 3,
                pull_requests: vec![10, 11],
            }))
        );
        assert_eq!(stack_from("[]"), Ok(None));
    }

    #[tokio::test]
    async fn github_cli_missing_program() {
        let cli = GithubCli::new("/no/such/gh-arc");
        assert!(matches!(
            cli.pull_request("o", "r", 1).await,
            Err(GithubCliError::Missing(_))
        ));
    }
}
