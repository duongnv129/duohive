//! User settings (TD §7, UI §4.10).

use std::collections::BTreeMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::usage::{DEFAULT_RAW_DAYS, DEFAULT_SUMMARY_DAYS, RAW_MAX_ROWS, RetentionLimits};

/// Colour theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Follow the terminal.
    #[default]
    Auto,
    /// Dark palette.
    Dark,
    /// Light palette.
    Light,
}

/// Reads and discards any value: the `org_layout` key of settings files written by 0.x builds
/// that had an Org layout setting is accepted and never written back (OIT-D4).
fn ignore_any<'de, D: serde::Deserializer<'de>>(d: D) -> Result<(), D::Error> {
    serde::de::IgnoredAny::deserialize(d).map(|_| ())
}

/// Which desktop alerts are on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AlertSettings {
    /// Alert when an agent needs you.
    pub needs_you: bool,
    /// Alert when an agent finishes.
    pub finished: bool,
}

impl Default for AlertSettings {
    fn default() -> Self {
        Self {
            needs_you: true,
            finished: true,
        }
    }
}

/// Everything in `settings.toml`; missing keys take their defaults.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each switch is an independent row of the Settings screen and key of settings.toml"
)]
pub struct Settings {
    /// What Duo calls the user.
    pub your_name: Option<String>,
    /// Colour theme.
    pub theme: Theme,
    /// Minutes of silence before an agent counts as quiet (minimum 1, D19).
    pub quiet_after_minutes: u32,
    /// Desktop alerts.
    pub alerts: AlertSettings,
    /// Show each agent's last reply on its row (UI §4.11).
    pub show_last_reply: bool,
    /// A legacy `org_layout` line: any value loads, nothing is written back.
    #[serde(
        rename = "org_layout",
        default,
        skip_serializing,
        deserialize_with = "ignore_any"
    )]
    #[doc(hidden)]
    pub legacy_org_layout: (),
    /// Reduce motion.
    pub reduce_motion: bool,
    /// Resume agents that were working, waiting or starting after a restart (TD §5.7).
    pub resume_after_restart: bool,
    /// Record tasks and feature use on this machine (TD §5.8).
    pub record_usage: bool,
    /// Offer a review card after enough finished tasks (needs `record_usage`).
    pub offer_reviews: bool,
    /// Show the Duo chat pane (hidden by default, UI §3).
    pub show_chat: bool,
    /// Days a raw task row is kept (minimum 1).
    pub usage_raw_days: u32,
    /// Days a daily summary and a counter are kept (minimum 1).
    pub usage_summary_days: u32,
    /// Key overrides.
    pub keys: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            your_name: None,
            theme: Theme::Auto,
            quiet_after_minutes: 5,
            alerts: AlertSettings::default(),
            show_last_reply: true,
            legacy_org_layout: (),
            reduce_motion: false,
            resume_after_restart: true,
            record_usage: true,
            offer_reviews: true,
            show_chat: false,
            usage_raw_days: DEFAULT_RAW_DAYS,
            usage_summary_days: DEFAULT_SUMMARY_DAYS,
            keys: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// The quiet threshold: `quiet_after_minutes`, at least one minute.
    pub fn quiet_after(&self) -> Duration {
        Duration::from_secs(u64::from(self.quiet_after_minutes.max(1)) * 60)
    }

    /// How long recorded usage is kept; each period is at least one day.
    pub fn usage_limits(&self) -> RetentionLimits {
        RetentionLimits {
            raw_days: self.usage_raw_days.max(1),
            summary_days: self.usage_summary_days.max(1),
            raw_max_rows: RAW_MAX_ROWS,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_defaults() {
        let s = Settings::default();
        assert_eq!(s.quiet_after_minutes, 5);
        assert_eq!(s.quiet_after(), Duration::from_secs(300));
        assert!(s.show_last_reply);
        assert!(s.resume_after_restart);
        assert_eq!(s.theme, Theme::Auto);
        assert!(s.alerts.needs_you && s.alerts.finished);
        assert!(!s.reduce_motion && s.keys.is_empty() && s.your_name.is_none());
    }

    #[test]
    fn quiet_minimum_is_one_minute() {
        let s = Settings {
            quiet_after_minutes: 0,
            ..Default::default()
        };
        assert_eq!(s.quiet_after(), Duration::from_secs(60));
    }

    #[test]
    fn partial_toml_fills_defaults() {
        let s: Settings = toml::from_str("quiet_after_minutes = 9\ntheme = \"dark\"").unwrap();
        assert_eq!(s.quiet_after_minutes, 9);
        assert_eq!(s.theme, Theme::Dark);
        assert!(s.show_last_reply);
    }

    #[test]
    fn a_legacy_org_layout_line_loads_and_is_not_written_back() {
        for value in ["boxes", "tree", "grid"] {
            let s: Settings =
                toml::from_str(&format!("theme = \"dark\"\norg_layout = \"{value}\"")).unwrap();
            assert_eq!(s.theme, Theme::Dark);
            let text = toml::to_string(&s).unwrap();
            assert!(!text.contains("org_layout"), "{text}");
        }
    }

    #[test]
    fn unknown_keys_are_rejected() {
        assert!(toml::from_str::<Settings>("quiet_after_mins = 3").is_err());
        assert!(toml::from_str::<Settings>("[alerts]\nnot_a_key = true").is_err());
    }

    #[test]
    fn defaults_record_and_offer_and_hide_chat() {
        let s = Settings::default();
        assert!(s.record_usage && s.offer_reviews);
        assert!(!s.show_chat);
        assert_eq!((s.usage_raw_days, s.usage_summary_days), (14, 183));
        let limits = s.usage_limits();
        assert_eq!((limits.raw_days, limits.summary_days), (14, 183));
        assert_eq!(limits.raw_max_rows, crate::usage::RAW_MAX_ROWS);
    }

    #[test]
    fn a_v1_file_without_the_new_keys_loads_with_defaults() {
        let s: Settings = toml::from_str("theme = \"dark\"\nresume_after_restart = false").unwrap();
        assert!(s.record_usage && s.offer_reviews && !s.show_chat);
        assert_eq!((s.usage_raw_days, s.usage_summary_days), (14, 183));
    }

    #[test]
    fn retention_days_below_one_are_raised_to_one() {
        let s = Settings {
            usage_raw_days: 0,
            usage_summary_days: 0,
            ..Default::default()
        };
        let limits = s.usage_limits();
        assert_eq!((limits.raw_days, limits.summary_days), (1, 1));
    }
}
