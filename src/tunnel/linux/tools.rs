//! Privileged command execution for the Linux tunnel helper.

use std::io::Write;
use std::process::{Command, Stdio};

/// Absolute paths (Ubuntu merged-usr) for tools run by the root helper, so a
/// poisoned PATH cannot redirect privileged command execution.
fn absolute_tool(tool: &str) -> &str {
    match tool {
        "nft" => "/usr/sbin/nft",
        "ip" => "/usr/bin/ip",
        "sysctl" => "/usr/sbin/sysctl",
        "ss" => "/usr/bin/ss",
        "nmcli" => "/usr/bin/nmcli",
        "systemctl" => "/usr/bin/systemctl",
        "ping" => "/usr/bin/ping",
        other => other,
    }
}

pub(crate) fn run(tool: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(absolute_tool(tool))
        .args(args)
        .output()
        .map_err(|e| format!("Falha ao executar {tool}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{tool}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub(super) fn run_with_input(tool: &str, args: &[&str], input: &str) -> Result<(), String> {
    let mut child = Command::new(absolute_tool(tool))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Falha ao executar {tool}: {e}"))?;
    let written = child
        .stdin
        .take()
        .expect("stdin configured")
        .write_all(input.as_bytes());
    let output = child
        .wait_with_output()
        .map_err(|e| format!("Falha ao executar {tool}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{tool}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    written.map_err(|e| format!("Falha ao enviar configuração para {tool}: {e}"))
}

pub(super) fn policy_rule(action: &str, priority: &str, selector: &[&str]) -> Result<(), String> {
    let mut args = vec!["-4", "rule", action, "priority", priority];
    args.extend_from_slice(selector);
    run("ip", &args).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privileged_tools_use_absolute_paths() {
        assert_eq!(absolute_tool("nft"), "/usr/sbin/nft");
        assert_eq!(absolute_tool("ip"), "/usr/bin/ip");
        assert_eq!(absolute_tool("sysctl"), "/usr/sbin/sysctl");
        assert_eq!(absolute_tool("ss"), "/usr/bin/ss");
        assert_eq!(absolute_tool("nmcli"), "/usr/bin/nmcli");
        assert_eq!(absolute_tool("systemctl"), "/usr/bin/systemctl");
        assert_eq!(absolute_tool("ping"), "/usr/bin/ping");
        assert_eq!(absolute_tool("custom-tool"), "custom-tool");
    }
}
