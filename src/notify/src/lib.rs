use chrono::{DateTime, Timelike, Utc};
use logforge_core::{LogforgeError, NotificationItem, Result, Severity};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotifierStatus {
    pub installed: bool,
    pub autostart_path: PathBuf,
}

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

pub fn sanitize_notification_text(
    event_kind: &str,
    severity: Severity,
    record_label: &str,
    record_id: Option<i64>,
) -> (String, String) {
    let id_suffix = record_id.map(|id| format!(" #{id}")).unwrap_or_default();
    let clean_kind: String = event_kind
        .chars()
        .filter(|c| !c.is_control())
        .take(48)
        .collect();
    let title = format!(
        "{} LogForge-SIEM: {}",
        severity.icon_glyph(),
        clean_kind.trim()
    );
    let clean_label: String = record_label
        .chars()
        .filter(|c| !c.is_control())
        .take(96)
        .collect();
    let summary = format!("[{}]{} {}", severity.label(), id_suffix, clean_label.trim());
    (title, summary)
}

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
        base.join("autostart").join("logforge-notifier.desktop")
    }
}

pub fn notifier_status_at(autostart_file: &Path) -> NotifierStatus {
    NotifierStatus {
        installed: autostart_file.exists(),
        autostart_path: autostart_file.to_path_buf(),
    }
}

pub fn install_notifier_at(
    autostart_file: &Path,
    binary_path: &Path,
    db_path: &Path,
) -> Result<NotifierStatus> {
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

pub fn uninstall_notifier_at(autostart_file: &Path) -> Result<NotifierStatus> {
    if autostart_file.exists() {
        std::fs::remove_file(autostart_file).map_err(|e| LogforgeError::io(autostart_file, &e))?;
    }
    Ok(notifier_status_at(autostart_file))
}

pub fn dispatch_desktop_banner(item: &NotificationItem) -> bool {
    let Some(mut cmd) = notification_command(item) else {
        return false;
    };
    cmd.stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn notification_command(item: &NotificationItem) -> Option<std::process::Command> {
    #[cfg(target_os = "linux")]
    {
        let mut cmd = std::process::Command::new("notify-send");
        cmd.arg(&item.title).arg(&item.summary);
        Some(cmd)
    }
    #[cfg(target_os = "macos")]
    {
        let script = "on run argv\n display notification (item 2 of argv) with title (item 1 of argv)\nend run";
        let mut cmd = std::process::Command::new("osascript");
        cmd.arg("-e")
            .arg(script)
            .arg(&item.title)
            .arg(&item.summary);
        Some(cmd)
    }
    #[cfg(target_os = "windows")]
    {
        let script = concat!(
            "[reflection.assembly]::LoadWithPartialName('System.Windows.Forms') > $null; ",
            "$n = New-Object System.Windows.Forms.NotifyIcon; ",
            "$n.Icon = [System.Drawing.SystemIcons]::Information; ",
            "$n.Visible = $true; ",
            "$n.ShowBalloonTip(5000, $env:LOGFORGE_TITLE, $env:LOGFORGE_SUMMARY, 0); ",
            "Start-Sleep -Seconds 5; $n.Dispose()",
        );
        let mut cmd = std::process::Command::new("powershell");
        cmd.arg("-NoProfile")
            .arg("-NonInteractive")
            .arg("-WindowStyle")
            .arg("Hidden")
            .arg("-Command")
            .arg(script)
            .env("LOGFORGE_TITLE", &item.title)
            .env("LOGFORGE_SUMMARY", &item.summary);
        Some(cmd)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> NotificationItem {
        NotificationItem {
            id: 7,
            event_kind: "ssh_failure".to_string(),
            severity: Severity::High,
            title: "SSH failure".to_string(),
            summary: "[High] #7 repeated authentication failure".to_string(),
            target_kind: Some("source".to_string()),
            target_id: Some(3),
            read: false,
            created_at: Utc::now(),
        }
    }

    #[test]
    fn every_supported_platform_maps_to_a_command_and_nowhere_else_does_not() {
        let item = sample();
        let cmd = notification_command(&item).expect("no command on this platform");
        let program = cmd.get_program().to_string_lossy().to_ascii_lowercase();
        #[cfg(target_os = "linux")]
        assert_eq!(program, "notify-send");
        #[cfg(target_os = "macos")]
        assert_eq!(program, "osascript");
        #[cfg(target_os = "windows")]
        assert_eq!(program, "powershell");
        assert!(!program.is_empty());
    }

    #[test]
    fn the_notification_text_cannot_carry_a_shell_break_out() {
        let (title, summary) = sanitize_notification_text(
            "ssh_failure\u{1b}[2J\nrm -rf /",
            Severity::High,
            "O'Brien $(reboot) `id` \u{1b}[31m\r\nsecond line",
            Some(9),
        );
        assert!(!title.contains('\u{1b}'));
        assert!(!title.contains('\n'));
        assert!(!summary.contains('\u{1b}'));
        assert!(!summary.contains('\n'));
        assert!(!summary.contains('\r'));
        assert!(
            title.chars().count() <= 67,
            "title is {} chars",
            title.chars().count()
        );
        assert!(
            summary.chars().count() <= 106,
            "summary is {} chars",
            summary.chars().count()
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn the_windows_banner_passes_its_text_through_the_environment() {
        let item = sample();
        let cmd = notification_command(&item).unwrap();
        let env: Vec<(String, String)> = cmd
            .get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().to_string(),
                    v.unwrap_or_default().to_string_lossy().to_string(),
                )
            })
            .collect();
        assert!(env.contains(&("LOGFORGE_TITLE".to_string(), item.title.clone())));
        assert!(env.contains(&("LOGFORGE_SUMMARY".to_string(), item.summary.clone())));
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().to_string())
            .collect();
        assert!(
            !args.iter().any(|a| a.contains(&item.title)),
            "the title was spliced into the script text"
        );
    }
}
