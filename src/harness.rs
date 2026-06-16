use crate::agent::canonical_harness;
use crate::models::{ShellResponse, Terminal};
use anyhow::{Context, Result, anyhow};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::time::timeout;

#[derive(Debug, Clone)]
pub struct HarnessInfo {
    pub name: String,
    pub executable: Option<PathBuf>,
    pub available: bool,
}

pub fn detect_harness(name: &str) -> HarnessInfo {
    let canonical = canonical_harness(name);
    let binary = match canonical.as_str() {
        "claude-sdk" => "claude",
        "codex" => "codex",
        "pi" => "pi",
        "cursor" => "cursor-agent",
        "antigravity" => "antigravity",
        "openai-agents" => "python",
        "local" => {
            return HarnessInfo {
                name: canonical,
                executable: None,
                available: true,
            };
        }
        other => other,
    };
    let executable = which::which(binary).ok();
    HarnessInfo {
        name: canonical,
        available: executable.is_some(),
        executable,
    }
}

pub fn detect_all() -> Vec<HarnessInfo> {
    [
        "local",
        "claude-sdk",
        "codex",
        "pi",
        "cursor",
        "openai-agents",
    ]
    .into_iter()
    .map(detect_harness)
    .collect()
}

pub async fn run_shell(
    command: &str,
    cwd: impl AsRef<Path>,
    timeout_ms: Option<u64>,
) -> Result<ShellResponse> {
    let cwd = cwd.as_ref().to_path_buf();
    let child = Command::new(shell_program())
        .arg(shell_flag())
        .arg(command)
        .current_dir(&cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("failed to spawn shell command: {command}"))?;

    let wait = child.wait_with_output();
    let output = match timeout(Duration::from_millis(timeout_ms.unwrap_or(120_000)), wait).await {
        Ok(result) => result?,
        Err(_) => {
            return Err(anyhow!(
                "command timed out after {} ms",
                timeout_ms.unwrap_or(120_000)
            ));
        }
    };

    Ok(ShellResponse {
        command: command.to_string(),
        cwd,
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        exit_code: output.status.code(),
        allowed: true,
        policy: None,
    })
}

pub async fn run_harness_command(
    harness: &str,
    args: &[String],
    cwd: impl AsRef<Path>,
) -> Result<ShellResponse> {
    let info = detect_harness(harness);
    if info.name == "local" {
        let command = if args.is_empty() {
            "pwd".to_string()
        } else {
            args.join(" ")
        };
        return run_shell(&command, cwd, None).await;
    }

    let executable = info
        .executable
        .ok_or_else(|| anyhow!("harness executable is not installed for {}", info.name))?;
    let child = Command::new(&executable)
        .args(args)
        .current_dir(cwd.as_ref())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("failed to spawn {}", executable.display()))?;
    let output = child.wait_with_output().await?;
    Ok(ShellResponse {
        command: format!("{} {}", executable.display(), args.join(" ")),
        cwd: cwd.as_ref().to_path_buf(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        exit_code: output.status.code(),
        allowed: true,
        policy: None,
    })
}

pub fn fallback_reply(harness: &str, message: &str) -> String {
    format!(
        "[{harness}] Message recorded. Native model execution is intentionally delegated to the installed harness CLI; this Rust server preserved the session, event stream, and API response for: {message}"
    )
}

pub async fn fill_terminal_output(mut terminal: Terminal) -> Terminal {
    match run_shell(&terminal.command, &terminal.cwd, Some(120_000)).await {
        Ok(output) => {
            terminal.output = format!("{}{}", output.stdout, output.stderr);
            terminal.exit_code = output.exit_code;
        }
        Err(error) => {
            terminal.output = error.to_string();
            terminal.exit_code = Some(1);
        }
    }
    terminal.updated_at = crate::models::now();
    terminal
}

fn shell_program() -> &'static str {
    if cfg!(windows) { "cmd" } else { "sh" }
}

fn shell_flag() -> &'static str {
    if cfg!(windows) { "/C" } else { "-c" }
}
