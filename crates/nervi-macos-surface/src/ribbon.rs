use std::time::{Duration, Instant};

use nervi_surface_core::{
    frame::JobView,
    palette::{BLACK, Rgb, WHITE},
    ribbon::{Run, length_factor, weighted_runs},
    status::StatusClass,
    store::JobsSnapshot,
};
use time::OffsetDateTime;
use tray_icon::{BadIcon, Icon};

use crate::{
    panel::list::{is_member, sections},
    preferences::{Preferences, RibbonMotion},
};

pub(crate) const FRAME_INTERVAL: Duration = Duration::from_millis(50);
const WIDTH_TRANSITION: Duration = Duration::from_millis(280);
const IDLE_WIDTH: f32 = 22.;
const ACTIVE_SLOT: f32 = 120.;
const SHIMMER_PERIOD: f32 = 1.8;
const MAX_BLEND: f32 = 0.045;
const NEIGHBOR_BLEND: f32 = 0.28;
const IDLE_OPACITY: f32 = 0.55;
/// Nervi's mark, left of the strip: the logo whole, 18 pt square, in one
/// colour like the menu bar's own icons, then a gap.
const MARK: &[u8] = include_bytes!("../assets/menu-icon.png");
const MARK_SLOT: f32 = 18.;
const MARK_GAP: f32 = 4.;

pub(crate) struct Ribbon {
    prefs: Preferences,
    runs: Vec<Run>,
    total: usize,
    /// Only to repaint when the hub comes and goes. A ribbon retained from a
    /// lost hub is not faded.
    offline: bool,
    from_width: f32,
    changed: Instant,
    clock: Instant,
}

impl Ribbon {
    pub(crate) fn new(now: Instant, prefs: Preferences) -> Self {
        Self {
            prefs,
            runs: Vec::new(),
            total: 0,
            offline: false,
            from_width: (IDLE_WIDTH * prefs.ribbon_length_scale).round().max(14.),
            changed: now,
            clock: now,
        }
    }

    pub(crate) fn replace(&mut self, snapshot: &JobsSnapshot, now: Instant, motion: bool) -> bool {
        let order = painted(&snapshot.jobs, &self.prefs);
        let counts = merged_runs(
            order
                .into_iter()
                .map(|index| StatusClass::of(&snapshot.jobs[index])),
        );
        let runs = weighted_runs(&counts);
        let total = snapshot.summary.total;
        let offline_changed = self.offline != snapshot.offline;
        self.offline = snapshot.offline;
        if self.runs == runs && self.total == total {
            return offline_changed;
        }

        if !self.has_ambient_motion() {
            self.clock = now;
        }
        if self.total != total {
            self.from_width = self.width(now, motion);
            self.changed = now;
            self.total = total;
        }
        self.runs = runs;
        true
    }

    pub(crate) fn set_preferences(&mut self, prefs: Preferences, now: Instant) {
        let width = self.target_width();
        self.prefs = prefs;
        if width != self.target_width() {
            self.from_width = width;
            self.changed = now;
        }
    }

    fn target_width(&self) -> f32 {
        if self.total == 0 {
            (IDLE_WIDTH * self.prefs.ribbon_length_scale)
                .round()
                .max(14.)
        } else {
            ((28. + 72. * length_factor(self.total)) * self.prefs.ribbon_length_scale)
                .clamp(16., ACTIVE_SLOT)
                .round()
        }
    }

    fn width(&self, now: Instant, motion: bool) -> f32 {
        if !motion {
            return self.target_width();
        }
        let elapsed = (now - self.changed).as_secs_f32();
        let progress = elapsed / WIDTH_TRANSITION.as_secs_f32();
        if progress >= 1. {
            return self.target_width();
        }
        let eased = progress * progress * (3. - 2. * progress);
        self.from_width + (self.target_width() - self.from_width) * eased
    }

    fn has_ambient_motion(&self) -> bool {
        self.shimmers() || self.runs.iter().any(|run| self.pulse(run.class).is_some())
    }

    fn shimmers(&self) -> bool {
        !self.runs.is_empty()
            && matches!(
                self.prefs.ribbon_motion_style,
                RibbonMotion::Shimmer | RibbonMotion::Full
            )
    }

    fn pulse(&self, class: StatusClass) -> Option<(f32, f32)> {
        match self.prefs.ribbon_motion_style {
            RibbonMotion::TransitionsOnly | RibbonMotion::Shimmer => None,
            RibbonMotion::Breathe
                if !matches!(class, StatusClass::Running | StatusClass::Waiting) =>
            {
                None
            }
            _ => pulse(class),
        }
    }

    fn needs_width_frame(&self, now: Instant, motion: bool) -> bool {
        motion && self.from_width != self.target_width() && now - self.changed < WIDTH_TRANSITION
    }

    pub(crate) fn needs_frame(&self, now: Instant) -> bool {
        self.has_ambient_motion() || self.needs_width_frame(now, true)
    }

    /// Each run's colour, lifted by its pulse when motion is on.
    fn run_colors(&self, elapsed: f32, dark: bool, motion: bool) -> Vec<Rgb> {
        self.runs
            .iter()
            .map(|run| {
                let lift = if motion {
                    self.pulse(run.class)
                        .map_or(0., |(period, amplitude)| {
                            let phase = (elapsed % period) / period * std::f32::consts::TAU;
                            amplitude * (1. - phase.cos()) * 0.5
                        })
                        .min(0.16)
                } else {
                    0.
                };
                self.prefs
                    .status_colors
                    .shown(run.class, dark)
                    .blend(WHITE, lift)
            })
            .collect()
    }

    pub(crate) fn frame(&self, now: Instant, dark: bool, motion: bool) -> RibbonFrame {
        let width = self.width(now, motion);
        let elapsed = (now - self.clock).as_secs_f32();
        let colors = self.run_colors(elapsed, dark, motion);

        let idle = colors.is_empty();
        let mut stops = if idle {
            let inactive = self.prefs.status_colors.shown(StatusClass::Inactive, dark);
            vec![(0., inactive), (1., inactive)]
        } else {
            let mut stops = vec![(0., colors[0])];
            let mut edge = 0.;
            for (index, pair) in self.runs.windows(2).enumerate() {
                edge += pair[0].weight;
                let blend = MAX_BLEND.min(pair[0].weight.min(pair[1].weight) * NEIGHBOR_BLEND);
                stops.push((edge - blend, colors[index]));
                stops.push((edge + blend, colors[index + 1]));
            }
            stops.push((1., colors[colors.len() - 1]));
            stops
        };

        if motion && self.shimmers() {
            stops = with_shimmer(&stops, elapsed, dark, width - 4.);
        }

        RibbonFrame {
            stops,
            width,
            height: self.prefs.ribbon_thickness,
            dark,
            slot_width: width,
            opacity: if idle { IDLE_OPACITY } else { 1. },
            mark: self.prefs.ribbon_icon,
        }
    }
}

/// The jobs the ribbon paints, left to right, as indices into `jobs`: the
/// panel's roots in its order under the active grouping, then — when
/// Settings paints members too — the problem and attention members, in hub
/// order.
fn painted(jobs: &[JobView], prefs: &Preferences) -> Vec<usize> {
    let roots = sections(jobs, prefs.panel_group_mode, OffsetDateTime::now_utc())
        .into_iter()
        .flat_map(|section| section.roots)
        .filter(|&index| jobs[index].extensions.hub.paints_ribbon);
    let elevated = (0..jobs.len()).filter(|&index| {
        let job = &jobs[index];
        !prefs.ribbon_roots_only
            && is_member(job)
            && matches!(
                StatusClass::of(job),
                StatusClass::Problem | StatusClass::Attention
            )
    });
    roots.chain(elevated).collect()
}

/// Neighbouring jobs of one status merge into one band.
fn merged_runs(statuses: impl Iterator<Item = StatusClass>) -> Vec<(StatusClass, usize)> {
    let mut runs: Vec<(StatusClass, usize)> = Vec::new();
    for status in statuses {
        match runs.last_mut() {
            Some((last, count)) if *last == status => *count += 1,
            _ => runs.push((status, 1)),
        }
    }
    runs
}

fn pulse(class: StatusClass) -> Option<(f32, f32)> {
    match class {
        StatusClass::Problem => Some((0.9, 0.18)),
        StatusClass::Attention => Some((1.4, 0.16)),
        StatusClass::Waiting | StatusClass::Running => Some((2.2, 0.12)),
        StatusClass::Monitor => Some((2.8, 0.10)),
        _ => None,
    }
}

type Stop = (f32, Rgb);

fn sample(stops: &[Stop], x: f32) -> Rgb {
    for pair in stops.windows(2) {
        let (left, from) = pair[0];
        let (right, to) = pair[1];
        if x <= right && left < right {
            return from.blend(to, (x - left) / (right - left));
        }
    }
    stops[stops.len() - 1].1
}

fn with_shimmer(stops: &[Stop], elapsed: f32, dark: bool, width: f32) -> Vec<Stop> {
    let center = -0.35 + 1.7 * ((elapsed % SHIMMER_PERIOD) / SHIMMER_PERIOD);
    let profile = [(-1., 0.), (-0.36, 0.4), (0., 1.), (0.36, 0.4), (1., 0.)]
        .map(|(offset, intensity)| (center + offset * 0.24_f32.max(10. / width), intensity));
    let peak = if dark { 0.20 } else { 0.14 };
    let mut points: Vec<_> = stops
        .iter()
        .map(|stop| stop.0)
        .chain(
            profile
                .iter()
                .map(|stop| stop.0)
                .filter(|x| *x > 0. && *x < 1.),
        )
        .collect();
    points.sort_unstable_by(f32::total_cmp);
    points.dedup();

    points
        .into_iter()
        .map(|x| {
            let intensity = profile
                .windows(2)
                .find_map(|pair| {
                    let (left, low) = pair[0];
                    let (right, high) = pair[1];
                    (left..=right)
                        .contains(&x)
                        .then(|| low + (high - low) * (x - left) / (right - left))
                })
                .unwrap_or_default();
            (x, sample(stops, x).blend(WHITE, peak * intensity))
        })
        .collect()
}

pub(crate) struct RibbonFrame {
    stops: Vec<Stop>,
    width: f32,
    height: f32,
    slot_width: f32,
    opacity: f32,
    dark: bool,
    /// Nervi's mark stands left of the strip.
    mark: bool,
}

/// The mark's coverage, one byte a pixel, read once; empty if it cannot be.
fn mark_alpha() -> &'static (Vec<u8>, u32, u32) {
    static ALPHA: std::sync::OnceLock<(Vec<u8>, u32, u32)> = std::sync::OnceLock::new();
    ALPHA.get_or_init(|| {
        let read = || -> Result<(Vec<u8>, u32, u32), png::DecodingError> {
            let mut decoder = png::Decoder::new(std::io::Cursor::new(MARK));
            decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::EXPAND);
            let mut reader = decoder.read_info()?;
            let mut buf = vec![0; reader.output_buffer_size().unwrap_or_default()];
            let info = reader.next_frame(&mut buf)?;
            let channels = info.color_type.samples();
            let alpha = buf[..info.buffer_size()]
                .chunks(channels)
                .map(|p| p[channels - 1])
                .collect();
            Ok((alpha, info.width, info.height))
        };
        read().unwrap_or_else(|error| {
            tracing::error!(%error, "cannot read the menu bar mark");
            (Vec::new(), 0, 0)
        })
    })
}

/// The mark as a PNG in the menu bar's text colour, for the Settings preview.
fn mark_png(dark: bool) -> std::sync::Arc<gpui::Image> {
    let (alpha, width, height) = mark_alpha();
    let ink = if dark { WHITE } else { BLACK };
    let pixels: Vec<u8> = alpha
        .iter()
        .flat_map(|&a| [ink.r, ink.g, ink.b, a])
        .collect();
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, *width, *height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&pixels);
        }
    }
    std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, bytes))
}

impl RibbonFrame {
    /// The static Settings sample uses the same weighted stops and dimensions
    /// as the tray, without keeping an animation timer or image cache alive.
    pub(crate) fn preview(self) -> impl gpui::IntoElement {
        use gpui::{
            ParentElement, Styled, div, img, linear_color_stop, linear_gradient,
            prelude::FluentBuilder, px, rgb,
        };
        let (mark, dark) = (self.mark, self.dark);
        let width = self.width - 4.;
        let stop = |color: Rgb, at| {
            linear_color_stop(rgb(u32::from_be_bytes([0, color.r, color.g, color.b])), at)
        };
        let mut strip = div()
            .flex()
            .w(px(width))
            .h(px(self.height))
            .opacity(self.opacity);
        for pair in self.stops.windows(2) {
            let [(left, start), (right, end)] = [pair[0], pair[1]];
            let mut segment = div()
                .w(px((right - left) * width))
                .h_full()
                .bg(linear_gradient(90., stop(start, 0.), stop(end, 1.)));
            if left == 0. {
                segment = segment.rounded_l_full();
            }
            if right == 1. {
                segment = segment.rounded_r_full();
            }
            strip = strip.child(segment);
        }
        div()
            .flex()
            .items_center()
            .gap(px(MARK_GAP))
            .when(mark, |row| {
                row.child(img(mark_png(dark)).size(px(MARK_SLOT)))
            })
            .child(strip)
    }

    #[cfg(windows)]
    pub(crate) fn icon(&self) -> Result<Icon, BadIcon> {
        // Explorer provides a square slot. Keep the ribbon thickness and scale its length to the available width.
        let icon = Self {
            slot_width: 18.,
            width: 4. + (self.width / ACTIVE_SLOT).clamp(0., 1.) * 14.,
            height: self.height,
            stops: self.stops.clone(),
            dark: self.dark,
            opacity: self.opacity,
            // Explorer's slot is square: the strip alone.
            mark: false,
        };
        let (rgba, width, height) = icon.raster();
        Icon::from_rgba(rgba, width, height)
    }

    #[cfg(not(windows))]
    pub(crate) fn icon(&self) -> Result<Icon, BadIcon> {
        let (pixels, width, height) = self.raster();
        Icon::from_rgba(pixels, width, height)
    }

    pub(crate) fn raster(&self) -> (Vec<u8>, u32, u32) {
        const SCALE: f32 = 2.;
        // tray-icon maps the image's height to 18 logical points.
        let mark_width = if self.mark {
            ((MARK_SLOT + MARK_GAP) * SCALE) as u32
        } else {
            0
        };
        let canvas_width = (self.slot_width * SCALE).ceil() as u32 + mark_width;
        let canvas_height = (18. * SCALE) as u32;
        let strip_width = ((self.width - 4.) * SCALE).round() as u32;
        let right = canvas_width - (2. * SCALE) as u32;
        let radius = self.height * SCALE / 2.;
        let radius_x = radius.min(strip_width as f32 / 2.);
        let stroke = if self.dark { WHITE } else { BLACK };
        let mut pixels = vec![0; (canvas_width * canvas_height * 4) as usize];
        for column in 0..strip_width {
            let x = column as f32 + 0.5;
            let from_cap = (radius_x - x)
                .max(x - (strip_width as f32 - radius_x))
                .max(0.)
                * (radius / radius_x);
            let color = sample(&self.stops, x / strip_width as f32);
            for y in 0..canvas_height {
                let from_center = y as f32 + 0.5 - canvas_height as f32 / 2.;
                let edge = radius - from_cap.hypot(from_center);
                let coverage = (edge + 0.5).clamp(0., 1.);
                if coverage == 0. {
                    continue;
                }
                // The original uses a half-point primary-color stroke over
                // the sRGB fill. Keep the body at the selected status color.
                let color = color.blend(stroke, 0.22 * (1. - edge.max(0.)).max(0.));
                let alpha = (self.opacity * coverage * 255.).round() as u8;
                let index = ((y * canvas_width + right - strip_width + column) * 4) as usize;
                pixels[index..index + 4].copy_from_slice(&[color.r, color.g, color.b, alpha]);
            }
        }
        if self.mark {
            let (alpha, width, height) = mark_alpha();
            let top = canvas_height.saturating_sub(*height) / 2;
            for y in 0..(*height).min(canvas_height) {
                for x in 0..(*width).min(mark_width) {
                    let a = alpha[(y * width + x) as usize];
                    if a > 0 {
                        let index = (((top + y) * canvas_width + x) * 4) as usize;
                        pixels[index..index + 4]
                            .copy_from_slice(&[stroke.r, stroke.g, stroke.b, a]);
                    }
                }
            }
        }
        (pixels, canvas_width, canvas_height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::GroupMode;
    use nervi_surface_core::palette::color_of;

    #[test]
    fn status_boundaries_are_blended_with_pure_color_on_both_sides() {
        let now = Instant::now();
        let mut ribbon = Ribbon::new(now, Preferences::default());
        ribbon.runs = weighted_runs(&[(StatusClass::Problem, 1), (StatusClass::Running, 1)]);
        let frame = ribbon.frame(now, false, false);
        let problem = color_of(StatusClass::Problem);
        let running = color_of(StatusClass::Running);

        assert_eq!(sample(&frame.stops, 0.4), problem);
        assert_eq!(sample(&frame.stops, 0.5), problem.blend(running, 0.5));
        assert_eq!(sample(&frame.stops, 0.6), running);
    }

    #[test]
    fn an_offline_hub_keeps_the_ribbon_as_it_was_and_repaints_on_each_flip() {
        let now = Instant::now();
        let mut ribbon = Ribbon::new(now, Preferences::default());
        let live = JobsSnapshot {
            jobs: nervi_surface_core::testkit::jobs(serde_json::json!([{"id": "a"}])),
            summary: nervi_surface_core::frame::HubSummary {
                total: 1,
                ..Default::default()
            },
            ..Default::default()
        };
        let stale = JobsSnapshot {
            offline: true,
            ..live.clone()
        };
        assert!(ribbon.replace(&live, now, false));
        let before = ribbon.frame(now, false, false);

        assert!(ribbon.replace(&stale, now, false));
        assert!(!ribbon.replace(&stale, now, false));
        let after = ribbon.frame(now, false, false);
        assert_eq!(after.opacity, 1.);
        assert_eq!(after.stops, before.stops);
        assert!(ribbon.replace(&live, now, false));
    }

    #[test]
    fn the_ribbon_follows_the_panel_order_for_each_grouping() {
        let jobs = nervi_surface_core::testkit::jobs(serde_json::json!([
            {"id": "busy", "machineId": "zed", "alias": "zed", "current": {"type": "tool"}},
            {"id": "done", "machineId": "alpha", "alias": "alpha", "lifecycle": "ended", "outcome": "success"},
            {"id": "failed", "machineId": "zed", "alias": "zed", "lifecycle": "ended", "outcome": "failure"},
            {"id": "kid", "machineId": "zed", "alias": "zed", "outcome": "failure", "lifecycle": "ended",
             "extensions": {"role": "member", "groupId": "busy"}}
        ]));
        let order = |grouping, roots_only| -> Vec<&str> {
            let prefs = Preferences {
                panel_group_mode: grouping,
                ribbon_roots_only: roots_only,
                ..Preferences::default()
            };
            painted(&jobs, &prefs)
                .into_iter()
                .map(|index| jobs[index].id.as_str())
                .collect()
        };
        assert_eq!(order(GroupMode::Priority, true), ["failed", "busy", "done"]);
        assert_eq!(order(GroupMode::Status, true), ["failed", "busy", "done"]);
        assert_eq!(order(GroupMode::Machine, true), ["done", "failed", "busy"]);
        assert_eq!(
            order(GroupMode::Priority, false),
            ["failed", "busy", "done", "kid"]
        );
    }

    #[test]
    fn neighbouring_statuses_merge_into_one_band() {
        use StatusClass::{Problem, Running};
        assert_eq!(
            merged_runs([Running, Running, Problem, Running].into_iter()),
            [(Running, 2), (Problem, 1), (Running, 1)]
        );
    }

    #[test]
    fn shimmer_moves_across_the_strip_and_reduce_motion_freezes_it() {
        let now = Instant::now();
        let mut ribbon = Ribbon::new(
            now,
            Preferences {
                ribbon_motion_style: RibbonMotion::Full,
                ..Preferences::default()
            },
        );
        ribbon.total = 1;
        ribbon.runs = weighted_runs(&[(StatusClass::Running, 1)]);
        let left = now + Duration::from_millis(635);
        let right = now + Duration::from_millis(1165);

        let left_frame = ribbon.frame(left, false, true);
        let right_frame = ribbon.frame(right, false, true);
        assert!(sample(&left_frame.stops, 0.25).r > sample(&left_frame.stops, 0.75).r);
        assert!(sample(&right_frame.stops, 0.75).r > sample(&right_frame.stops, 0.25).r);
        assert_eq!(
            ribbon.frame(left, false, false).stops,
            ribbon.frame(right, false, false).stops
        );
    }

    #[test]
    fn tray_is_as_wide_as_its_strip_and_preserves_the_rounded_caps_and_saturated_body() {
        let now = Instant::now();
        let prefs = Preferences {
            ribbon_icon: false,
            ..Preferences::default()
        };
        let mut ribbon = Ribbon::new(now, prefs);
        ribbon.total = 3;
        ribbon.runs = weighted_runs(&[(StatusClass::Running, 3)]);
        let frame = ribbon.frame(now, false, false);
        let (pixels, width, _) = frame.raster();
        let right = width - 4;
        let left = right - ((frame.width - 4.) * 2.) as u32;
        let alpha = |x, y| pixels[((y * width + x) * 4 + 3) as usize];

        // The strip and its 2pt inset on each side: no empty slot beside it.
        assert_eq!(width, (frame.width * 2.) as u32);
        assert_eq!(left, 4);
        assert_eq!(alpha(left - 1, 18), 0);
        assert!(alpha(left, 18) > 200);
        assert!(alpha(right - 1, 18) > 200);
        assert_eq!(alpha(right, 18), 0);
        assert_eq!(alpha(left, 12), 0);
        assert_eq!(alpha(right - 1, 12), 0);
        let center = ((18 * width + (left + right) / 2) * 4) as usize;
        let running = color_of(StatusClass::Running);
        assert_eq!(
            &pixels[center..center + 4],
            &[running.r, running.g, running.b, 255]
        );
        assert_eq!(ribbon.width(now, true), 35.);
        assert_eq!(ribbon.width(now + WIDTH_TRANSITION, true), frame.width);
    }

    #[test]
    fn the_mark_stands_left_of_the_strip_in_the_menu_bar_s_ink() {
        let now = Instant::now();
        let mut ribbon = Ribbon::new(now, Preferences::default());
        ribbon.total = 3;
        ribbon.runs = weighted_runs(&[(StatusClass::Running, 3)]);
        let frame = ribbon.frame(now, true, false);
        let (pixels, width, height) = frame.raster();
        // The strip's slot, and 22 pt more for the mark and its gap.
        assert_eq!(width, (frame.width * 2.) as u32 + 44);
        let (alpha, mark_width, mark_height) = mark_alpha();
        assert_eq!((*mark_width, *mark_height, height), (36, 36, 36));
        // Wherever the mark covers, the pixel is the dark menu bar's white.
        let covered = (0..36 * 36)
            .find(|&i| alpha[i] > 200)
            .expect("the mark covers something");
        let (x, y) = (covered as u32 % 36, covered as u32 / 36);
        let at = ((y * width + x) * 4) as usize;
        assert_eq!(&pixels[at..at + 3], &[WHITE.r, WHITE.g, WHITE.b]);
        // Nothing of the mark in its gap.
        assert!((0..height).all(|y| pixels[((y * width + 37) * 4 + 3) as usize] == 0));
    }
}
