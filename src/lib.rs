//! SigmaOS hostnamectl — system hostname and identity management.
//!
//! Manages the static hostname, pretty hostname, chassis type, and
//! operating system identity fields (like a hostnamed service).

#![forbid(unsafe_code)]

use chrono::{DateTime, Utc};
pub mod system;

pub use system::{
    kernel_hostname, kernel_release, read_machine_info, read_static_hostname, set_kernel_hostname,
    write_pretty_hostname, write_static_hostname,
};

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

/// Errors that can occur in hostname operations.
#[derive(Debug, Error)]
pub enum HostnameError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("Invalid hostname: {0}")]
    InvalidHostname(String),
}

/// Chassis type of the machine.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ChassisType {
    /// Desktop workstation.
    Desktop,
    /// Laptop.
    Laptop,
    /// Server.
    Server,
    /// Tablet.
    Tablet,
    /// Handheld device.
    Handheld,
    /// Convertible laptop/tablet.
    Convertible,
    /// Detachable tablet/laptop.
    Detachable,
    /// Embedded device.
    Embedded,
    /// Virtual machine.
    Vm,
    /// Container.
    Container,
    /// Unknown chassis type.
    Unknown,
}

impl ChassisType {
    /// Returns the chassis name.
    pub fn as_str(&self) -> &str {
        match self {
            ChassisType::Desktop => "desktop",
            ChassisType::Laptop => "laptop",
            ChassisType::Server => "server",
            ChassisType::Tablet => "tablet",
            ChassisType::Handheld => "handheld",
            ChassisType::Convertible => "convertible",
            ChassisType::Detachable => "detachable",
            ChassisType::Embedded => "embedded",
            ChassisType::Vm => "vm",
            ChassisType::Container => "container",
            ChassisType::Unknown => "unknown",
        }
    }

    /// Parses a chassis type from string.
    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "desktop" => ChassisType::Desktop,
            "laptop" => ChassisType::Laptop,
            "server" => ChassisType::Server,
            "tablet" => ChassisType::Tablet,
            "handheld" => ChassisType::Handheld,
            "convertible" => ChassisType::Convertible,
            "detachable" => ChassisType::Detachable,
            "embedded" => ChassisType::Embedded,
            "vm" => ChassisType::Vm,
            "container" => ChassisType::Container,
            _ => ChassisType::Unknown,
        }
    }
}

/// System identity state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostIdentity {
    /// Static hostname (kernel hostname).
    pub static_hostname: String,
    /// Pretty hostname (human-friendly, may contain spaces/UTF-8).
    pub pretty_hostname: Option<String>,
    /// Transient hostname (DHCP-assigned, falls back to static).
    pub transient_hostname: Option<String>,
    /// Chassis type.
    pub chassis: ChassisType,
    /// Operating system name.
    pub os_name: String,
    /// Operating system version.
    pub os_version: String,
    /// Operating system ID (e.g. "sigmaos").
    pub os_id: String,
    /// Kernel release string.
    pub kernel_release: Option<String>,
    /// Whether the identity is locked (prevents DHCP override).
    pub locked: bool,
    /// When the identity was last changed.
    pub updated_at: DateTime<Utc>,
    /// When the identity was created.
    pub created_at: DateTime<Utc>,
}

impl HostIdentity {
    /// Creates a new identity with defaults.
    pub fn new(static_hostname: String) -> Result<Self, HostnameError> {
        Self::validate_hostname(&static_hostname)?;
        let now = Utc::now();
        Ok(Self {
            static_hostname,
            pretty_hostname: None,
            transient_hostname: None,
            chassis: ChassisType::Unknown,
            os_name: "SigmaOS".to_string(),
            os_version: String::new(),
            os_id: "sigmaos".to_string(),
            kernel_release: None,
            locked: false,
            updated_at: now,
            created_at: now,
        })
    }

    /// Validates a hostname per RFC 1123.
    pub fn validate_hostname(name: &str) -> Result<(), HostnameError> {
        if name.is_empty() || name.len() > 253 {
            return Err(HostnameError::InvalidHostname(name.to_string()));
        }
        for label in name.split('.') {
            if label.is_empty() || label.len() > 63 {
                return Err(HostnameError::InvalidHostname(name.to_string()));
            }
            if !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return Err(HostnameError::InvalidHostname(name.to_string()));
            }
            if label.starts_with('-') || label.ends_with('-') {
                return Err(HostnameError::InvalidHostname(name.to_string()));
            }
        }
        Ok(())
    }

    /// Sets the static hostname.
    pub fn set_static_hostname(&mut self, name: String) -> Result<(), HostnameError> {
        Self::validate_hostname(&name)?;
        self.static_hostname = name;
        self.updated_at = Utc::now();
        Ok(())
    }

    /// Sets the pretty hostname (allows UTF-8 and spaces).
    pub fn set_pretty_hostname(&mut self, name: Option<String>) {
        self.pretty_hostname = name;
        self.updated_at = Utc::now();
    }

    /// Sets the transient hostname.
    pub fn set_transient_hostname(&mut self, name: Option<String>) {
        self.transient_hostname = name;
        self.updated_at = Utc::now();
    }

    /// Returns the effective hostname (transient > pretty > static).
    pub fn effective_hostname(&self) -> &str {
        self.transient_hostname
            .as_deref()
            .or(self.pretty_hostname.as_deref())
            .unwrap_or(&self.static_hostname)
    }
}

/// Hostname manager with JSON persistence.
pub struct HostnameManager {
    pub identity: HostIdentity,
    pub state_path: PathBuf,
}

impl HostnameManager {
    /// Creates a new manager, loading state if present.
    pub fn new(state_path: PathBuf) -> Result<Self, HostnameError> {
        let identity = if state_path.exists() {
            let content = fs::read_to_string(&state_path)?;
            serde_json::from_str(&content)?
        } else {
            let hostname = std::env::var("HOSTNAME").unwrap_or_else(|_| "sigmaos".to_string());
            HostIdentity::new(hostname)?
        };
        Ok(Self {
            identity,
            state_path,
        })
    }

    /// Persists state to disk.
    pub fn save(&self) -> Result<(), HostnameError> {
        if let Some(parent) = self.state_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(
            &self.state_path,
            serde_json::to_string_pretty(&self.identity)?,
        )?;
        Ok(())
    }

    /// Sets the static hostname.
    pub fn set_hostname(&mut self, name: &str) -> Result<(), HostnameError> {
        self.identity.set_static_hostname(name.to_string())
    }

    /// Sets the pretty hostname.
    pub fn set_pretty(&mut self, name: Option<&str>) {
        self.identity
            .set_pretty_hostname(name.map(|s| s.to_string()));
    }

    /// Sets the chassis type.
    pub fn set_chassis(&mut self, chassis: ChassisType) {
        self.identity.chassis = chassis;
        self.identity.updated_at = Utc::now();
    }

    /// Sets the OS version.
    pub fn set_os_version(&mut self, version: &str) {
        self.identity.os_version = version.to_string();
        self.identity.updated_at = Utc::now();
    }

    /// Sets the kernel release.
    pub fn set_kernel_release(&mut self, release: &str) {
        self.identity.kernel_release = Some(release.to_string());
        self.identity.updated_at = Utc::now();
    }

    /// Locks or unlocks the hostname.
    pub fn set_locked(&mut self, locked: bool) {
        self.identity.locked = locked;
        self.identity.updated_at = Utc::now();
    }

    /// Returns a status summary.
    pub fn status(&self) -> String {
        format!(
            "Static hostname: {}\nPretty hostname: {}\nChassis: {}\nOS: {} {}\nKernel: {}\nLocked: {}",
            self.identity.static_hostname,
            self.identity.pretty_hostname.as_deref().unwrap_or("(unset)"),
            self.identity.chassis.as_str(),
            self.identity.os_name,
            self.identity.os_version,
            self.identity.kernel_release.as_deref().unwrap_or("(unknown)"),
            self.identity.locked,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_valid_hostnames() {
        assert!(HostIdentity::validate_hostname("sigmaos").is_ok());
        assert!(HostIdentity::validate_hostname("my-host.example.com").is_ok());
        assert!(HostIdentity::validate_hostname("host-1").is_ok());
    }

    #[test]
    fn test_invalid_hostnames() {
        assert!(HostIdentity::validate_hostname("").is_err());
        assert!(HostIdentity::validate_hostname("-bad").is_err());
        assert!(HostIdentity::validate_hostname("bad-").is_err());
        assert!(HostIdentity::validate_hostname("bad host").is_err());
        assert!(HostIdentity::validate_hostname("bad_host").is_err());
        assert!(HostIdentity::validate_hostname("a..b").is_err());
    }

    #[test]
    fn test_identity_creation() {
        let id = HostIdentity::new("sigmaos".to_string()).unwrap();
        assert_eq!(id.static_hostname, "sigmaos");
        assert_eq!(id.os_name, "SigmaOS");
        assert_eq!(id.os_id, "sigmaos");
        assert!(!id.locked);
    }

    #[test]
    fn test_effective_hostname_priority() {
        let mut id = HostIdentity::new("static".to_string()).unwrap();
        assert_eq!(id.effective_hostname(), "static");

        id.set_pretty_hostname(Some("Pretty Host".to_string()));
        assert_eq!(id.effective_hostname(), "Pretty Host");

        id.set_transient_hostname(Some("dhcp-host".to_string()));
        assert_eq!(id.effective_hostname(), "dhcp-host");
    }

    #[test]
    fn test_set_hostname_validation() {
        let mut id = HostIdentity::new("old".to_string()).unwrap();
        assert!(id.set_static_hostname("new-host".to_string()).is_ok());
        assert_eq!(id.static_hostname, "new-host");
        assert!(id.set_static_hostname("bad host".to_string()).is_err());
    }

    #[test]
    fn test_chassis_types() {
        assert_eq!(ChassisType::parse("laptop"), ChassisType::Laptop);
        assert_eq!(ChassisType::parse("server"), ChassisType::Server);
        assert_eq!(ChassisType::parse("vm"), ChassisType::Vm);
        assert_eq!(ChassisType::parse("invalid"), ChassisType::Unknown);
        assert_eq!(ChassisType::Desktop.as_str(), "desktop");
    }

    #[test]
    fn test_manager_persistence() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("hostname.json");
        let mut mgr = HostnameManager::new(path.clone()).unwrap();
        mgr.set_hostname("testbox").unwrap();
        mgr.set_pretty(Some("Test Box"));
        mgr.set_chassis(ChassisType::Desktop);
        mgr.save().unwrap();

        let loaded = HostnameManager::new(path).unwrap();
        assert_eq!(loaded.identity.static_hostname, "testbox");
        assert_eq!(loaded.identity.chassis, ChassisType::Desktop);
        assert_eq!(
            loaded.identity.pretty_hostname,
            Some("Test Box".to_string())
        );
    }

    #[test]
    fn test_status_output() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("hostname.json");
        let mut mgr = HostnameManager::new(path).unwrap();
        mgr.set_hostname("workstation").unwrap();
        let status = mgr.status();
        assert!(status.contains("workstation"));
        assert!(status.contains("SigmaOS"));
    }

    #[test]
    fn test_lock() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("hostname.json");
        let mut mgr = HostnameManager::new(path).unwrap();
        mgr.set_locked(true);
        assert!(mgr.identity.locked);
        mgr.set_locked(false);
        assert!(!mgr.identity.locked);
    }

    #[test]
    fn test_os_fields() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("hostname.json");
        let mut mgr = HostnameManager::new(path).unwrap();
        mgr.set_os_version("1.0");
        mgr.set_kernel_release("7.0.0");
        assert_eq!(mgr.identity.os_version, "1.0");
        assert_eq!(mgr.identity.kernel_release, Some("7.0.0".to_string()));
    }
}
