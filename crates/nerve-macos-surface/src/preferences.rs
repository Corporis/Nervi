use nerve_surface_core::{
    palette::{Rgb, WHITE, color_of},
    status::StatusClass,
};
use objc2_foundation::{NSString, NSUserDefaults};
use serde::Deserialize;

use crate::settings_blob;

/// The preview's own overrides live in the shared suite beside the blob,
/// under `nerve.gpui.*`: the preview is their one writer, as Nerve.app and
/// Nerve Settings are the blob's (`SettingsBlob.merged`). Each is read over
/// the blob's field of the same name, and Swift's `SettingsStore` absorbs it
/// into the blob and clears it (`PreviewOverride` in `Persistence.swift`).
const PANEL_WIDTH: &str = "nerve.gpui.panelWidth";
const PANEL_HEIGHT: &str = "nerve.gpui.panelHeight";
const PANEL_GROUP: &str = "nerve.gpui.panelGroupMode";
/// Only ever written `true`: the blob's flag OR this one.
const FIRST_RUN: &str = "nerve.gpui.hasCompletedFirstRun";
/// Fitting the panel to its rows has no Swift counterpart to absorb it, so
/// it stays the preview's own.
const FIT_PANEL: &str = "nerve.gpui.fitPanel";

/// The smallest and largest panel width, in points: Swift's
/// `SettingsStore.panelWidthRange`.
pub(crate) const PANEL_WIDTH_RANGE: (f32, f32) = (280., 560.);
/// The smallest and largest saved panel height, in points: Swift's
/// `SettingsStore.panelHeightRange`. A fitted panel may be shorter.
pub(crate) const PANEL_HEIGHT_RANGE: (f32, f32) = (180., 720.);
/// Dark backgrounds lift every status colour this far toward white.
const DARK_LIFT: f32 = 0.04;

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Preferences {
    #[serde(deserialize_with = "known_or_default")]
    pub(crate) status_colors: Palette,
    pub(crate) ribbon_thickness: f32,
    pub(crate) ribbon_length_scale: f32,
    pub(crate) panel_width: f32,
    pub(crate) panel_height: f32,
    #[serde(deserialize_with = "known_or_default")]
    pub(crate) panel_group_mode: GroupMode,
    #[serde(deserialize_with = "known_or_default")]
    pub(crate) panel_member_visibility: MemberVisibility,
    #[serde(deserialize_with = "deserialize_panel_columns")]
    pub(crate) panel_columns: [bool; 4],
    pub(crate) fit_panel: bool,
    pub(crate) hide_when_idle: bool,
    pub(crate) animations_enabled: bool,
    pub(crate) respect_system_reduce_motion: bool,
    #[serde(deserialize_with = "known_or_default")]
    pub(crate) ribbon_motion_style: RibbonMotion,
    pub(crate) ribbon_roots_only: bool,
    /// The welcome coach was finished or skipped (`panel::coach`).
    pub(crate) has_completed_first_run: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            status_colors: Palette::default(),
            ribbon_thickness: 7.,
            ribbon_length_scale: 1.6,
            panel_width: 460.,
            panel_height: 360.,
            panel_group_mode: GroupMode::default(),
            panel_member_visibility: MemberVisibility::default(),
            panel_columns: DEFAULT_PANEL_COLUMNS,
            fit_panel: true,
            hide_when_idle: false,
            animations_enabled: true,
            respect_system_reduce_motion: true,
            ribbon_motion_style: RibbonMotion::default(),
            ribbon_roots_only: true,
            has_completed_first_run: false,
        }
    }
}

impl Preferences {
    pub(crate) fn load() -> Self {
        let mut prefs: Self = settings_blob::read()
            .and_then(|blob| match serde_json::from_slice(&blob) {
                Ok(prefs) => Some(prefs),
                Err(error) => {
                    tracing::error!(%error, "cannot read the shared settings blob");
                    None
                }
            })
            .unwrap_or_default();
        if let Some(suite) = settings_blob::suite() {
            prefs.apply_overrides(&suite);
        }
        prefs.clamped()
    }

    /// The preview's own keys win over the blob where they are set.
    fn apply_overrides(&mut self, suite: &NSUserDefaults) {
        let has = |key: &NSString| suite.objectForKey(key).is_some();
        let key = NSString::from_str(PANEL_WIDTH);
        if has(&key) {
            self.panel_width = suite.floatForKey(&key);
        }
        let key = NSString::from_str(PANEL_HEIGHT);
        if has(&key) {
            self.panel_height = suite.floatForKey(&key);
        }
        let key = NSString::from_str(FIT_PANEL);
        if has(&key) {
            self.fit_panel = suite.boolForKey(&key);
        }
        if suite.boolForKey(&NSString::from_str(FIRST_RUN)) {
            self.has_completed_first_run = true;
        }
        let group = suite.integerForKey(&NSString::from_str(PANEL_GROUP));
        if let Some(mode) = group_mode(group) {
            self.panel_group_mode = mode;
        }
    }

    pub(crate) fn clamped(mut self) -> Self {
        self.ribbon_thickness = self.ribbon_thickness.clamp(3., 12.);
        self.ribbon_length_scale = self.ribbon_length_scale.clamp(0.5, 4.);
        self.panel_width = self
            .panel_width
            .clamp(PANEL_WIDTH_RANGE.0, PANEL_WIDTH_RANGE.1);
        self.panel_height = self
            .panel_height
            .clamp(PANEL_HEIGHT_RANGE.0, PANEL_HEIGHT_RANGE.1);
        self
    }

    /// Write the preview's own keys that changed; never the blob.
    pub(crate) fn save_changes(self, previous: Self) {
        let Some(suite) = settings_blob::suite() else {
            return;
        };
        for (key, value, previous) in [
            (PANEL_WIDTH, self.panel_width, previous.panel_width),
            (PANEL_HEIGHT, self.panel_height, previous.panel_height),
        ] {
            if value != previous {
                suite.setFloat_forKey(value, &NSString::from_str(key));
            }
        }
        if self.has_completed_first_run && !previous.has_completed_first_run {
            suite.setBool_forKey(true, &NSString::from_str(FIRST_RUN));
        }
        if self.fit_panel != previous.fit_panel {
            suite.setBool_forKey(self.fit_panel, &NSString::from_str(FIT_PANEL));
        }
        if self.panel_group_mode != previous.panel_group_mode {
            suite.setInteger_forKey(
                group_code(self.panel_group_mode),
                &NSString::from_str(PANEL_GROUP),
            );
        }
    }
}

/// `nerve.gpui.panelGroupMode` as Swift's `SettingsStore` reads it: 1-based,
/// 0 (absent) for none.
fn group_mode(code: isize) -> Option<GroupMode> {
    let index = usize::try_from(code).ok()?.checked_sub(1)?;
    GroupMode::ALL.get(index).copied()
}

fn group_code(mode: GroupMode) -> isize {
    match mode {
        GroupMode::Priority => 1,
        GroupMode::Status => 2,
        GroupMode::Machine => 3,
    }
}

impl gpui::Global for Preferences {}

/// A value this build does not know (a newer Swift enum case, say) costs
/// that one field its default, not the whole blob.
fn known_or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

const DEFAULT_PANEL_COLUMNS: [bool; 4] = [true, true, false, true];

fn deserialize_panel_columns<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<[bool; 4], D::Error> {
    let saved = Option::<Vec<String>>::deserialize(deserializer)?.unwrap_or_default();
    // The Swift store keeps this order and drops the retired producer/status columns.
    let columns = ["name", "summary", "machine", "updated"]
        .map(|column| saved.iter().any(|value| value == column));
    Ok(if columns.contains(&true) {
        columns
    } else {
        DEFAULT_PANEL_COLUMNS
    })
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MemberVisibility {
    Never,
    #[default]
    Attention,
    All,
}

impl MemberVisibility {
    pub(crate) fn shows(self, status: StatusClass) -> bool {
        match self {
            Self::Never => false,
            Self::Attention => matches!(status, StatusClass::Problem | StatusClass::Attention),
            Self::All => true,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum RibbonMotion {
    #[default]
    TransitionsOnly,
    Breathe,
    Shimmer,
    StatusPulse,
    Full,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum GroupMode {
    #[default]
    Priority,
    Status,
    #[serde(alias = "source")]
    Machine,
}

impl GroupMode {
    pub(crate) const ALL: [Self; 3] = [Self::Priority, Self::Status, Self::Machine];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Priority => "Priority",
            Self::Status => "Status",
            Self::Machine => "Machine",
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default)]
pub(crate) struct Palette {
    problem: Option<SavedColor>,
    attention: Option<SavedColor>,
    waiting: Option<SavedColor>,
    running: Option<SavedColor>,
    monitor: Option<SavedColor>,
    success: Option<SavedColor>,
    inactive: Option<SavedColor>,
}

impl Palette {
    pub(crate) fn color(self, class: StatusClass) -> Rgb {
        let saved = match class {
            StatusClass::Problem => self.problem,
            StatusClass::Attention => self.attention,
            StatusClass::Waiting => self.waiting,
            StatusClass::Running => self.running,
            StatusClass::Monitor => self.monitor,
            StatusClass::Success => self.success,
            StatusClass::Inactive => self.inactive,
        };
        saved.map_or_else(|| color_of(class), SavedColor::rgb)
    }

    /// The colour a status is drawn in on a light or dark background.
    pub(crate) fn shown(self, class: StatusClass, dark: bool) -> Rgb {
        self.color(class)
            .blend(WHITE, if dark { DARK_LIFT } else { 0. })
    }
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
struct SavedColor {
    r: f32,
    g: f32,
    b: f32,
}

impl SavedColor {
    fn rgb(self) -> Rgb {
        let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
        Rgb::new(channel(self.r), channel(self.g), channel(self.b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_swift_panel_preferences_and_ignores_retired_columns() {
        let prefs: Preferences = serde_json::from_str(
            r#"{"panelColumns":["machine","producer","name"],"panelMemberVisibility":"all"}"#,
        )
        .unwrap();

        assert_eq!(prefs.panel_columns, [true, false, true, false]);
        assert!(prefs.panel_member_visibility.shows(StatusClass::Running));

        for saved in ["{}", r#"{"panelColumns":["status"]}"#] {
            let prefs: Preferences = serde_json::from_str(saved).unwrap();
            assert_eq!(prefs.panel_columns, DEFAULT_PANEL_COLUMNS);
            assert!(!prefs.panel_member_visibility.shows(StatusClass::Running));
        }
    }

    #[test]
    fn the_group_override_round_trips_through_swifts_codes() {
        for mode in GroupMode::ALL {
            assert!(group_mode(group_code(mode)) == Some(mode));
        }
        assert!(group_mode(0).is_none());
        assert!(group_mode(-1).is_none());
        assert!(group_mode(4).is_none());
    }

    #[test]
    fn panel_size_uses_swifts_ranges() {
        let tiny = Preferences {
            panel_width: 10.,
            panel_height: 80.,
            ..Preferences::default()
        }
        .clamped();
        assert_eq!((tiny.panel_width, tiny.panel_height), (280., 180.));
        let blob: Preferences =
            serde_json::from_str(r#"{"panelWidth":500,"panelHeight":400}"#).unwrap();
        assert_eq!((blob.panel_width, blob.panel_height), (500., 400.));
    }

    #[test]
    fn the_first_run_is_done_once_the_blob_says_so() {
        assert!(!Preferences::default().has_completed_first_run);
        let blob: Preferences = serde_json::from_str(r#"{"hasCompletedFirstRun":true}"#).unwrap();
        assert!(blob.has_completed_first_run);
    }

    #[test]
    fn an_unknown_value_costs_one_field_not_the_whole_blob() {
        let prefs: Preferences = serde_json::from_str(
            r#"{"ribbonMotionStyle":"sparkle","panelGroupMode":"producer",
                "panelMemberVisibility":7,"statusColors":{"problem":{"r":1}},
                "hideWhenIdle":true,"ribbonThickness":9}"#,
        )
        .unwrap();

        assert!(prefs.hide_when_idle);
        assert_eq!(prefs.ribbon_thickness, 9.);
        assert!(prefs.ribbon_motion_style == RibbonMotion::TransitionsOnly);
        assert!(prefs.panel_group_mode == GroupMode::Priority);
        assert!(prefs.panel_member_visibility == MemberVisibility::Attention);
        assert!(prefs.status_colors == Palette::default());
    }
}
