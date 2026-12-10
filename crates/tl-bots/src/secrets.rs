use std::process::Command;
use tl_core::ports::{PortError, PortResult};

use tl_integrations::secrets::keychain_service as service;

pub fn read(name: &str) -> Option<String> {
    let out = Command::new("security").args(["find-generic-password", "-a", "threadline", "-s", &service(name), "-w"]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

pub fn write(name: &str, value: &str) -> PortResult<()> {
    let out = Command::new("security")
        .args(["add-generic-password", "-U", "-a", "threadline", "-s", &service(name), "-w", value])
        .output()
        .map_err(|e| PortError(e.to_string()))?;
    if !out.status.success() {
        return Err(PortError(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    Ok(())
}

pub fn remove(name: &str) {
    let _ = Command::new("security").args(["delete-generic-password", "-a", "threadline", "-s", &service(name)]).output();
}
