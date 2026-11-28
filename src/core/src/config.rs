//! Application settings with defaults, validation, and environment override inspection.

use crate::error::{LogforgeError, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Backpressure behavior when the bounded ingestion queue reaches capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DropPolicy {
    BlockReader,
    DropNewest,
}

impl DropPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BlockReader => "block_reader",
            Self::DropNewest => "drop_newest",
        }
    }

    pub fn parse(input: &str) -> Result<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "block" | "block_reader" => Ok(Self::BlockReader),
            "drop" | "drop_newest" => Ok(Self::DropNewest),
            other => Err(LogforgeError::validation(
                "ingest.drop_policy",
                format!("unknown policy '{other}'"),
                "Use 'block_reader' or 'drop_newest'.",
            )),
        }
    }
}

/// Active theme mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    Light,
    Dark,
    FollowSystem,
    HighContrast,
}

impl ThemeChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::FollowSystem => "follow_system",
            Self::HighContrast => "high_contrast",
        }
    }

    pub fn parse(input: &str) -> Result<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            "follow_system" | "system" => Ok(Self::FollowSystem),
            "high_contrast" | "contrast" => Ok(Self::HighContrast),
            other => Err(LogforgeError::validation(
                "appearance.theme",
                format!("unknown theme '{other}'"),
                "Use 'light', 'dark', 'follow_system', or 'high_contrast'.",
            )),
        }
    }
}

/// Palette preset selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaletteName {
    Brand,
    ForestAmber,
    CrimsonAmber,
    GraphiteCyan,
    PlumBrass,
    TealCoral,
    Custom {
        brand_hex: String,
        highlight_hex: String,
    },
}

/// Validated runtime settings persisted in the `settings` table and exportable as one file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub database_path: PathBuf,
    pub theme: ThemeChoice,
    pub palette: PaletteName,
    pub density_compact: bool,
    pub text_scale_percent: u16,
    pub reduced_motion: bool,
    pub rail_expanded: bool,
    pub last_screen: String,
    pub queue_capacity: usize,
    pub drop_policy: DropPolicy,
    pub default_rate_limit_lps: u32,
    pub default_timezone: String,
    pub raw_line_limit_bytes: usize,
    pub dedup_bucket_seconds: i64,
    pub default_rule_window_seconds: i64,
    pub default_suppression_seconds: i64,
    pub tcp_syslog_enabled: bool,
    pub tcp_syslog_bind: String,
    pub udp_syslog_enabled: bool,
    pub udp_syslog_bind: String,
    pub http_jsonl_enabled: bool,
    pub http_jsonl_bind: String,
    pub quiet_hours_start: Option<u8>,
    pub quiet_hours_end: Option<u8>,
    pub log_level: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        let default_db = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("logforge-siem")
            .join("logforge.db");
        Self {
            database_path: default_db,
            theme: ThemeChoice::Light,
            palette: PaletteName::Brand,
            density_compact: false,
            text_scale_percent: 100,
            reduced_motion: false,
            rail_expanded: true,
            last_screen: "overview".to_string(),
            queue_capacity: 8192,
            drop_policy: DropPolicy::BlockReader,
            default_rate_limit_lps: 50_000,
            default_timezone: "UTC".to_string(),
            raw_line_limit_bytes: 16_384,
            dedup_bucket_seconds: 60,
            default_rule_window_seconds: 300,
            default_suppression_seconds: 600,
            tcp_syslog_enabled: false,
            tcp_syslog_bind: "127.0.0.1:5514".to_string(),
            udp_syslog_enabled: false,
            udp_syslog_bind: "127.0.0.1:5514".to_string(),
            http_jsonl_enabled: false,
            http_jsonl_bind: "127.0.0.1:8514".to_string(),
            quiet_hours_start: None,
            quiet_hours_end: None,
            log_level: "info".to_string(),
        }
    }
}

impl AppConfig {
    /// Validates every configurable parameter before persistence.
    pub fn validate(&self) -> Result<()> {
        if !(100..=200).contains(&self.text_scale_percent) {
            return Err(LogforgeError::validation(
                "appearance.text_scale_percent",
                format!("{} is outside 100..=200", self.text_scale_percent),
                "Choose a text scale between 100 and 200 percent.",
            ));
        }
        if self.queue_capacity == 0 || self.queue_capacity > 1_000_000 {
            return Err(LogforgeError::validation(
                "ingest.queue_capacity",
                format!("{} is outside 1..=1000000", self.queue_capacity),
                "Set queue_capacity between 1 and 1,000,000.",
            ));
        }
        if self.raw_line_limit_bytes < 256 || self.raw_line_limit_bytes > 1_048_576 {
            return Err(LogforgeError::validation(
                "ingest.raw_line_limit_bytes",
                format!("{} is outside 256..=1048576", self.raw_line_limit_bytes),
                "Set raw_line_limit_bytes between 256 and 1,048,576.",
            ));
        }
        if self.dedup_bucket_seconds <= 0 {
            return Err(LogforgeError::validation(
                "ingest.dedup_bucket_seconds",
                "must be positive",
                "Set dedup_bucket_seconds to at least 1 second.",
            ));
        }
        if self.default_timezone.parse::<chrono_tz::Tz>().is_err()
            && !self.default_timezone.eq_ignore_ascii_case("UTC")
        {
            return Err(LogforgeError::validation(
                "ingest.default_timezone",
                format!("unrecognized IANA timezone '{}'", self.default_timezone),
                "Provide a valid IANA zone name such as 'UTC' or 'Europe/Athens'.",
            ));
        }
        for (name, bind) in [
            ("network.tcp_syslog_bind", &self.tcp_syslog_bind),
            ("network.udp_syslog_bind", &self.udp_syslog_bind),
            ("network.http_jsonl_bind", &self.http_jsonl_bind),
        ] {
            validate_loopback_bind(name, bind)?;
        }
        if let Some(h) = self.quiet_hours_start {
            if h > 23 {
                return Err(LogforgeError::validation(
                    "notifications.quiet_hours_start",
                    "hour must be 0..=23",
                    "Specify an hour from 0 to 23.",
                ));
            }
        }
        if let Some(h) = self.quiet_hours_end {
            if h > 23 {
                return Err(LogforgeError::validation(
                    "notifications.quiet_hours_end",
                    "hour must be 0..=23",
                    "Specify an hour from 0 to 23.",
                ));
            }
        }
        Ok(())
    }
}

/// Ensures optional listeners bind strictly to loopback addresses.
pub fn validate_loopback_bind(field: &str, addr: &str) -> Result<std::net::SocketAddr> {
    let parsed: std::net::SocketAddr = addr.parse().map_err(|_| {
        LogforgeError::validation(
            field,
            format!("invalid socket address '{addr}'"),
            "Use 127.0.0.1:<port> or [::1]:<port>.",
        )
    })?;
    if !parsed.ip().is_loopback() {
        return Err(LogforgeError::LoopbackOnly {
            reason: format!("{field} '{addr}' is not a loopback address"),
            fix: "Bind listeners only to 127.0.0.1 or ::1.".to_string(),
        });
    }
    Ok(parsed)
}
