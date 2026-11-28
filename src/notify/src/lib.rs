//! Sanitized notification formatting, quiet-hours evaluation, and per-user autostart notifier management.
//! Notification bodies never include secrets or full raw event content.

use chrono::{DateTime, Timelike, Utc};
use logforge_core::{LogforgeError, NotificationItem, Result, Severity};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Status of the per-user background notifier entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotifierStatus {
    pub installed: bool,
    pub autostart_path: PathBuf,
}

/// Checks whether `now` falls inside optional `[start_hour, end_hour)` quiet hours.
pub fn is_within_quiet_hours(now: DateTime<Utc>, start: Option<u8>, end: Option<u8>) -> bool {
    let (Some(s), Some(e)) = (start, end) else {
        return false;
    };
    let h = now.hour() as u8;
    if s == e {
        return false;
    }
    if s < e {
        h >= s && h < e
    } else {
        h >= s || h < e
    }
}

/// Formats a short, secret-free notification message containing only record kind, ID, severity, and rule/source metadata.
pub fn sanitize_notification_text(
    event_kind: &str,
    severity: Severity,
    record_label: &str,
    record_id: Option<i64>,
) -> (String, String) {
    let id_suffix = record_id
        .map(|id| format!(" #{id}"))
        .unwrap_or_default();
    let title = format!("{} LogForge-SIEM: {}", severity.icon_glyph(), event_kind);
    let clean_label: String = record_label
        .chars()
        .filter(|c| !c.is_control())
        .take(96)
        .collect();
    let summary = format!(
        "[{}]{} {}",
        severity.label(),
        id_suffix,
        clean_label.trim()
    );
    (title, summary)
}

/// Resolves the per-user autostart file path (requiring zero administrator rights).
pub fn user_autostart_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    #[cfg(target_os = "macos")]
    {
        base.join("LaunchAgents")
            .join("dev.sonix.logforge-notifier.plist")
    }
    #[cfg(target_os = "windows")]
    {
        base.join("LogForge-SIEM")
            .join("logforge-notifier-autostart.cmd")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        base.join("autostart")
            .join("logforge-notifier.desktop")
    }
}

pub fn notifier_status_at(autostart_file: &Path) -> NotifierStatus {
    NotifierStatus {
        installed: autostart_file.exists(),
        autostart_path: autostart_file.to_path_buf(),
    }
}

/// Writes a per-user autostart entry launching `logforge notifier run`.
pub fn install_notifier_at(autostart_file: &Path, binary_path: &Path, db_path: &Path) -> Result<NotifierStatus> {
    if let Some(parent) = autostart_file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| LogforgeError::io(parent, &e))?;
    }
    let bin = binary_path.display();
    let db = db_path.display();
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=LogForge-SIEM Notifier\nExec=\"{bin}\" --db \"{db}\" notifier run\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    );
    std::fs::write(autostart_file, content).map_err(|e| LogforgeError::io(autostart_file, &e))?;
    Ok(notifier_status_at(autostart_file))
}

/// Removes the per-user autostart entry if present.
pub fn uninstall_notifier_at(autostart_file: &Path) -> Result<NotifierStatus> {
    if autostart_file.exists() {
        std::fs::remove_file(autostart_file).map_err(|e| LogforgeError::io(autostart_file, &e))?;
    }
    Ok(notifier_status_at(autostart_file))
}

/// Dispatches an OS-level desktop alert when available, falling back cleanly without panicking on headless hosts.
pub fn dispatch_desktop_banner(item: &NotificationItem) -> bool {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("notify-send")
            .arg(&item.title)
            .arg(&item.summary)
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = item;
        false
    }
}
