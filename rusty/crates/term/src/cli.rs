//! Finding the Claude Code CLI.
use std::path::PathBuf;

/// What the user runs once in PowerShell to install Claude Code.
pub const INSTALL_CMD: &str = "irm https://claude.ai/install.ps1 | iex";

/// Fixed install places first, then PATH. Blocks (disk).
pub fn find() -> Option<PathBuf> {
    let h = rc_core::paths::home(); let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let c: Vec<PathBuf> = if cfg!(windows) {
        [Some(h.join(".local/bin/claude.exe")), env("APPDATA").map(|d| d.join("npm/claude.cmd")), env("LOCALAPPDATA").map(|d| d.join("Programs/claude/claude.exe"))].into_iter().flatten().collect()
    } else { vec![h.join(".local/bin/claude"), "/usr/local/bin/claude".into(), "/opt/homebrew/bin/claude".into()] };
    c.into_iter().find(|p| p.is_file()).or_else(|| rc_core::proc::which("claude"))
}
/// Can the address of the service be looked up? Blocks (network), nothing is sent to it.
pub fn online() -> bool { use std::net::ToSocketAddrs; ("api.anthropic.com", 443).to_socket_addrs().is_ok_and(|mut a| a.next().is_some()) }
