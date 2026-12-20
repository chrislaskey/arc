//! The person's login shell on the server's machine, which Arc runs its
//! terminals in and asks where programs are. Brought over from Code
//! Reviewer's `app/sessions/on_host.rs`.

use std::time::Duration;

use tokio::process::Command;

/// The shell when none is found.
const FALLBACK_SHELL: &str = "/bin/zsh";
/// How long the login shell may take to say where a program is.
const LOGIN_SHELL_TIMEOUT: Duration = Duration::from_secs(5);

/// The person's shell: `SHELL`, else the one macOS's directory service
/// names, else zsh.
pub async fn detect() -> String {
    if let Ok(shell) = std::env::var("SHELL")
        && !shell.is_empty()
    {
        return shell;
    }
    let user = std::env::var("USER").unwrap_or_default();
    let output = Command::new("dscl")
        .args([".", "-read", &format!("/Users/{user}"), "UserShell"])
        .output()
        .await;
    output
        .ok()
        .and_then(|output| {
            String::from_utf8_lossy(&output.stdout)
                .strip_prefix("UserShell:")
                .map(|shell| shell.trim().to_string())
        })
        .filter(|shell| !shell.is_empty())
        .unwrap_or_else(|| FALLBACK_SHELL.to_string())
}

/// Where the login shell finds `program`, since an app launched from
/// Finder doesn't get the PATH the person's terminal has. `None` when it
/// doesn't, or takes too long.
pub async fn command_path(shell: &str, program: &str) -> Option<String> {
    let login_shell = Command::new(shell)
        .args(["-l", "-c", &format!("command -v {program}")])
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(LOGIN_SHELL_TIMEOUT, login_shell)
        .await
        .ok()?
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with('/'))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn login_shells_command_path_finds_sh() {
        let found = command_path("/bin/sh", "sh").await.expect("sh is found");
        assert!(found.ends_with("/sh"), "{found}");
        assert_eq!(command_path("/bin/sh", "no-such-program-arc").await, None);
    }
}
