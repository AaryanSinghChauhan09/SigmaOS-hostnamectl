// SPDX-License-Identifier: GPL-3.0-or-later
//! Real system hostname state: `/etc/hostname`, `/etc/machine-info`,
//! and kernel hostname via the `hostname` command.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Read the static hostname from `/etc/hostname`.
pub fn read_static_hostname() -> std::io::Result<String> {
    Ok(fs::read_to_string("/etc/hostname")?.trim().to_string())
}

/// Parse `/etc/machine-info` (`KEY=value` lines, `#` comments).
pub fn read_machine_info() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Ok(text) = fs::read_to_string("/etc/machine-info") else {
        return map;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

/// Kernel release string (`/proc/sys/kernel/osrelease`).
pub fn kernel_release() -> String {
    fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Current kernel hostname (`/proc/sys/kernel/hostname`) — the
/// transient-or-static name the kernel actually uses.
pub fn kernel_hostname() -> String {
    fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Write the static hostname to `/etc/hostname`.
pub fn write_static_hostname(name: &str) -> std::io::Result<()> {
    fs::write("/etc/hostname", format!("{name}\n"))
}

/// Merge `key=value` into machine-info text, preserving comments and
/// unrelated lines. Pure function — unit-testable.
pub fn merge_machine_info(text: &str, key: &str, value: &str) -> String {
    let mut out = String::new();
    let mut done = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') || trimmed.is_empty() {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if let Some((k, _)) = line.split_once('=') {
            if k.trim() == key {
                out.push_str(&format!("{key}={value}\n"));
                done = true;
            } else {
                out.push_str(line);
                out.push('\n');
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !done {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("{key}={value}\n"));
    }
    out
}

/// Set `KEY=value` in `/etc/machine-info`, preserving other lines and
/// comments. Creates the file if missing.
pub fn write_machine_info(key: &str, value: &str) -> std::io::Result<()> {
    let path = Path::new("/etc/machine-info");
    let text = fs::read_to_string(path).unwrap_or_default();
    fs::write(path, merge_machine_info(&text, key, value))
}

/// Set PRETTY_HOSTNAME in /etc/machine-info; `None` removes it.
pub fn write_pretty_hostname(name: Option<&str>) -> std::io::Result<()> {
    match name {
        Some(n) => write_machine_info("PRETTY_HOSTNAME", n),
        None => remove_machine_info_key("PRETTY_HOSTNAME"),
    }
}

/// Remove a key from /etc/machine-info.
pub fn remove_machine_info_key(key: &str) -> std::io::Result<()> {
    let path = Path::new("/etc/machine-info");
    let Ok(text) = fs::read_to_string(path) else {
        return Ok(());
    };
    let mut out = String::new();
    for line in text.lines() {
        let is_key = line
            .split_once('=')
            .map(|(k, _)| k.trim() == key)
            .unwrap_or(false);
        if !is_key {
            out.push_str(line);
            out.push('\n');
        }
    }
    fs::write(path, out)
}

/// Set the kernel (transient) hostname via the `hostname` command.
/// Requires privileges.
pub fn set_kernel_hostname(name: &str) -> std::io::Result<()> {
    let status = std::process::Command::new("hostname").arg(name).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "hostname exited with {status}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn machine_info_merge() {
        let text = "# comment\nCHASSIS=desktop\nPRETTY_HOSTNAME=Old Name\n";
        let out = merge_machine_info(text, "PRETTY_HOSTNAME", "New Name");
        assert!(out.contains("CHASSIS=desktop"));
        assert!(out.contains("PRETTY_HOSTNAME=New Name"));
        assert!(!out.contains("Old Name"));
        assert!(out.contains("# comment"));

        // New key appended.
        let out2 = merge_machine_info("CHASSIS=desktop\n", "OS=SigmaOS", "1");
        assert!(out2.contains("CHASSIS=desktop"));
        assert!(out2.contains("OS=SigmaOS"));
    }
}
