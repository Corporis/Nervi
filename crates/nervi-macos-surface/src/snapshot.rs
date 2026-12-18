//! The panel, the ribbon and Settings drawn off screen to PNGs, for agents and
//! design files to look at without opening a window:
//! `NERVI_SNAPSHOT_DIR=<dir> cargo run -p nervi-macos-surface --features snapshot`.
//! On the main thread, as the Mac platform must be, so not a test.
//!
//! What is drawn is the app's own views over sample jobs that the hub's own
//! projection (`nervi_surface_core::testkit`) turns into a frame, on sample
//! machines that name nobody's Mac. While it draws ([`drawing`]), this
//! process neither reads nor writes the settings blob, reads the system's
//! accent or display options, or asks the hub anything. Beside the PNGs,
//! `tokens.json` is the panel's and Settings' colours and metrics as the code
//! has them, for a design file to be checked against.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use gpui::{
    App, AppContext, Global, HeadlessAppContext, IntoElement, Render, Rgba, Window, WindowHandle,
    div, px, size,
};
use nervi_surface_core::{
    status::StatusClass,
    store::{JobsSnapshot, JobsStore},
    testkit,
};
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::{
    panel::{
        self, COMPACT_START_HEIGHT, Panel,
        connection::OfflineSince,
        header::BAR_HEIGHT,
        row::{Column, ROW_HEIGHT},
        theme::{self, Display},
    },
    panel_icons::PanelIcons,
    preferences::{DARK_LIFT, PANEL_HEIGHT_RANGE, PANEL_WIDTH_RANGE, Palette, Preferences},
    ribbon::Ribbon,
    settings::{self, Health, Machine, Section, SettingsWindow},
};

/// The variable naming the folder the PNGs go to.
pub(crate) const DIR: &str = "NERVI_SNAPSHOT_DIR";
/// This Mac, as a snapshot names it.
pub(crate) const THIS_MAC: &str = testkit::SAMPLE_MACHINE;
/// The job whose details the expanded panel shows: the one that needs you.
const EXPANDED: &str = testkit::SAMPLE_ASK;
/// Draws so far, so that text, images and layout settle before a capture.
const SETTLE_PASSES: usize = 3;
/// The ribbon counts drawn, in jobs.
const RIBBON_COUNTS: [usize; 4] = [0, 1, 4, 6];
/// Pixels per point in a headless window, as in the ribbon's own raster.
const SCALE: f32 = 2.;

static DRAWING: AtomicBool = AtomicBool::new(false);

/// Whether this process is drawing snapshots: the settings blob, the
/// system's accent and display options and this Mac's name are then not
/// read, and the blob is never written.
pub(crate) fn drawing() -> bool {
    DRAWING.load(Ordering::Relaxed)
}

/// The height the panel last fitted itself to, read once it has laid out.
pub(crate) struct Fitted(pub(crate) f32);

impl Global for Fitted {}

/// The appearance windows draw in: a headless window is always light.
struct Appearance(bool);

impl Global for Appearance {}

/// Whether a snapshot draws dark, when one is drawing.
pub(crate) fn dark(cx: &App) -> Option<bool> {
    cx.try_global::<Appearance>().map(|appearance| appearance.0)
}

/// The jobs a snapshot shows where the app would show the hub's.
struct Sample(Arc<JobsSnapshot>);

impl Global for Sample {}

/// The sample jobs, when a snapshot is drawing.
pub(crate) fn jobs(cx: &App) -> Option<Arc<JobsSnapshot>> {
    cx.try_global::<Sample>()
        .map(|sample| Arc::clone(&sample.0))
}

/// Draw every snapshot into `out`, and `tokens.json` beside them.
pub(crate) fn draw(out: PathBuf) {
    DRAWING.store(true, Ordering::Relaxed);
    std::fs::create_dir_all(&out).expect("the snapshot folder");
    // The Windows headless platform supplies a placeholder text system. Use DirectWrite for the same glyphs as the live window.
    let platform = gpui_platform::current_platform(!cfg!(windows));
    let text = platform.text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text,
        Arc::new(PanelIcons),
        #[cfg(target_os = "macos")]
        gpui_platform::current_headless_renderer,
        #[cfg(windows)]
        || Ok(Some(Box::new(gpui_wgpu::WgpuHeadlessRenderer::new()?))),
    );
    let all = sample(RIBBON_COUNTS[RIBBON_COUNTS.len() - 1]);
    cx.update(|cx| {
        cx.set_global(prefs());
        cx.set_global(OfflineSince(None));
        cx.set_global(Sample(Arc::clone(&all.0)));
        theme::environment_changed(cx);
        #[cfg(target_os = "macos")]
        panel::install_row_actions(cx, crate::actions::MacRowActions);
        #[cfg(windows)]
        panel::install_row_actions(cx, crate::app::Desktop);
    });
    panels(&mut cx, &out, &all.0);
    for dark in [false, true] {
        cx.update(|cx| cx.set_global(Appearance(dark)));
        let (width, height) = crate::tray_menu::SIZE;
        let window = cx
            .open_window(size(px(width), px(height)), |window, cx| {
                cx.new(|cx| crate::tray_menu::TrayMenu::new("2 agents working".into(), window, cx))
            })
            .expect("a headless tray menu");
        save(
            &mut cx,
            window,
            &out,
            if dark {
                "tray-menu-dark"
            } else {
                "tray-menu-light"
            },
        );
    }
    settings_pages(&mut cx, &out, all.1);
    ribbons(&mut cx, &out);
    tokens(&out);
    println!("snapshots in {}", out.display());
}

/// The app's defaults, past the first run and having shown a job, so
/// nothing the panel draws asks to write the blob.
fn prefs() -> Preferences {
    Preferences {
        has_completed_first_run: true,
        has_seen_jobs: true,
        ..Preferences::default()
    }
}

/// One panel picture.
struct PanelState<'a> {
    name: &'a str,
    dark: bool,
    jobs: &'a Arc<JobsSnapshot>,
    expanded: Option<&'static str>,
    preferences: Preferences,
}

/// The panel in each state worth a picture.
fn panels(cx: &mut HeadlessAppContext, out: &Path, all: &Arc<JobsSnapshot>) {
    let shown = prefs();
    let offline = Arc::new(JobsSnapshot {
        offline: true,
        ..(**all).clone()
    });
    let empty = sample(0).0;
    let state = |name, dark, jobs, expanded| PanelState {
        name,
        dark,
        jobs,
        expanded,
        preferences: shown,
    };
    let states = [
        state("panel-dark", true, all, None),
        state("panel-light", false, all, None),
        state("panel-expanded-dark", true, all, Some(EXPANDED)),
        state("panel-expanded-light", false, all, Some(EXPANDED)),
        state("panel-empty-dark", true, &empty, None),
        state("panel-offline-dark", true, &offline, None),
        PanelState {
            preferences: Preferences {
                has_completed_first_run: false,
                ..shown
            },
            ..state("panel-coach-dark", true, &empty, None)
        },
        PanelState {
            preferences: Preferences {
                panel_width: PANEL_WIDTH_RANGE.0,
                panel_columns: [true; 4],
                ..shown
            },
            ..state("panel-narrow-dark", true, all, None)
        },
    ];
    let paired: Vec<_> = RIBBON_COUNTS
        .into_iter()
        .filter(|&count| count > 0)
        .map(|count| (count, sample(count).0))
        .collect();
    let names: Vec<_> = paired
        .iter()
        .map(|(count, _)| format!("panel-paired-{count}-dark"))
        .collect();
    for PanelState {
        name,
        dark,
        jobs,
        expanded,
        preferences,
    } in
        states.into_iter().chain(
            paired
                .iter()
                .zip(&names)
                .map(|((_, jobs), name)| PanelState {
                    name,
                    dark: true,
                    jobs,
                    expanded: None,
                    preferences: shown,
                }),
        )
    {
        cx.update(|cx| {
            cx.set_global(Appearance(dark));
            cx.set_global(preferences);
        });
        // First as tall as a panel may be, to fit; then at the fitted height.
        let tall = open_panel(cx, jobs, PANEL_HEIGHT_RANGE.1, expanded);
        let fitted = cx.update(|cx| cx.try_global::<Fitted>().map(|fitted| fitted.0));
        close(cx, tall);
        let height = fitted.unwrap_or(shown.panel_height);
        let window = open_panel(cx, jobs, height, expanded);
        save(cx, window, out, name);
    }
    cx.update(|cx| cx.set_global(shown));
}

fn open_panel(
    cx: &mut HeadlessAppContext,
    jobs: &Arc<JobsSnapshot>,
    height: f32,
    expanded: Option<&str>,
) -> WindowHandle<Panel> {
    let width = cx.update(|cx| cx.global::<Preferences>().panel_width);
    let jobs = Arc::clone(jobs);
    let window = cx
        .open_window(size(px(width), px(height)), |window, cx| {
            cx.new(|cx| Panel::new(jobs, window, cx))
        })
        .expect("a headless panel");
    if let Some(id) = expanded {
        window
            .update(cx, |panel, _, cx| panel.reveal(id, cx))
            .expect("the panel is open");
    }
    settle(cx, window);
    window
}

/// Every Settings page dark, plus General and Appearance light.
fn settings_pages(cx: &mut HeadlessAppContext, out: &Path, protocol: u32) {
    let pages = Section::ALL
        .into_iter()
        .map(|section| (section, true))
        .chain([(Section::General, false), (Section::Appearance, false)]);
    for (section, dark) in pages {
        cx.update(|cx| cx.set_global(Appearance(dark)));
        let bounds = size(px(settings::SIZE.0), px(settings::SIZE.1));
        let window = cx
            .open_window(bounds, |window, cx| {
                cx.new(|cx| {
                    SettingsWindow::sample(section, machines(), health(protocol), window, cx)
                })
            })
            .expect("a headless Settings window");
        settle(cx, window);
        let look = if dark { "dark" } else { "light" };
        let name = format!("settings-{}-{look}", section.title().to_lowercase());
        save(cx, window, out, &name);
    }
}

/// The hosts `/v1/machines` might list: connected, connecting, failed and off.
fn machines() -> Vec<Machine> {
    let rows = json!([
        {"id": "build", "host": "build", "user": "dev", "enabled": true,
         "autoConnect": true, "state": "connected"},
        {"id": "lab", "host": "lab", "hostName": "lab.internal", "user": "dev",
         "enabled": true, "autoConnect": true, "state": "connecting"},
        {"id": "staging", "host": "staging", "enabled": true, "state": "offline",
         "error": "ssh: connect to host staging port 22: Operation timed out"},
        {"id": "archive", "host": "archive", "enabled": false},
    ]);
    serde_json::from_value(rows).expect("sample machines")
}

/// A hub that answers, of this build's release.
fn health(protocol: u32) -> Health {
    serde_json::from_value(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "protocolVersion": protocol,
        "watchers": 2,
    }))
    .expect("sample health")
}

/// The ribbon as the menu bar shows it on a dark bar, for each count.
fn ribbons(cx: &mut HeadlessAppContext, out: &Path) {
    let prefs = prefs();
    for count in RIBBON_COUNTS {
        let (jobs, _) = sample(count);
        let now = Instant::now();
        let mut ribbon = Ribbon::new(now, prefs);
        ribbon.replace(&jobs, now, false);
        let (pixels, width, height) = ribbon.frame(now, true, false).raster();
        // A blank capture of the raster's size is an image to write it into:
        // GPUI's capture is the PNG writer this crate already has.
        let bounds = size(px(width as f32 / SCALE), px(height as f32 / SCALE));
        let window = cx
            .open_window(bounds, |_, cx| cx.new(|_| Blank))
            .expect("a headless window");
        settle(cx, window);
        let mut image = cx.capture_screenshot(window.into()).expect("capture");
        assert_eq!(image.dimensions(), (width, height), "the ribbon's raster");
        image.copy_from_slice(&pixels);
        image
            .save(out.join(format!("ribbon-{count}.png")))
            .expect("png");
        close(cx, window);
    }
}

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
    }
}

fn settle<V: 'static>(cx: &mut HeadlessAppContext, window: WindowHandle<V>) {
    for _ in 0..SETTLE_PASSES {
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, _| window.refresh())
            .expect("draw");
    }
}

fn save<V: 'static>(cx: &mut HeadlessAppContext, window: WindowHandle<V>, out: &Path, name: &str) {
    let image = cx.capture_screenshot(window.into()).expect("capture");
    image.save(out.join(format!("{name}.png"))).expect("png");
    close(cx, window);
}

fn close<V: 'static>(cx: &mut HeadlessAppContext, window: WindowHandle<V>) {
    // Gone already is as good as closed.
    let _ = cx.update_window(window.into(), |_, window, _| window.remove_window());
}

/// The first `count` of [`testkit::sample_jobs`], aged from now, as the
/// store holds them after one frame; and the frame's protocol version.
fn sample(count: usize) -> (Arc<JobsSnapshot>, u32) {
    let rows = testkit::sample_jobs(OffsetDateTime::now_utc());
    let rows: Vec<Value> = rows.as_array().expect("rows")[..count].to_vec();
    let frame = testkit::frame(&json!({ "jobs": rows }).to_string());
    let protocol = frame.protocol_version;
    let store = JobsStore::new();
    store.apply_frame(frame);
    (store.snapshot(), protocol)
}

/// `tokens.json`: the colours and metrics, read from the code that draws
/// them, so a design file is checked against these rather than a screenshot.
fn tokens(out: &Path) {
    let palette = Palette::default();
    let status = |dark: bool| {
        StatusClass::ALL
            .into_iter()
            .map(|class| {
                (
                    class.label().to_owned(),
                    json!(palette.shown(class, dark).hex()),
                )
            })
            .collect::<serde_json::Map<_, _>>()
    };
    let accents = [
        ("graphite", Some(-1)),
        ("red", Some(0)),
        ("orange", Some(1)),
        ("yellow", Some(2)),
        ("green", Some(3)),
        ("blue", None),
        ("purple", Some(5)),
        ("pink", Some(6)),
    ]
    .map(|(name, code)| {
        let pair = [false, true].map(|dark| hex(theme::accent_color(code, dark)));
        (name.to_owned(), json!({"light": pair[0], "dark": pair[1]}))
    })
    .into_iter()
    .collect::<serde_json::Map<_, _>>();
    let defaults = Preferences::default();
    let columns = Column::ALL
        .into_iter()
        .map(|column| {
            let width = column
                .width()
                .map(|(ideal, min)| json!({"ideal": ideal, "min": min}));
            (column.title().to_owned(), width.unwrap_or(json!("fill")))
        })
        .collect::<serde_json::Map<_, _>>();
    let tokens = json!({
        "panel": {
            "theme": {
                "light": panel_theme(false, false),
                "dark": panel_theme(true, false),
                "lightIncreaseContrast": panel_theme(false, true),
                "darkIncreaseContrast": panel_theme(true, true),
            },
            "width": {"default": defaults.panel_width,
                      "min": PANEL_WIDTH_RANGE.0, "max": PANEL_WIDTH_RANGE.1},
            "height": {"default": defaults.panel_height,
                       "min": PANEL_HEIGHT_RANGE.0, "max": PANEL_HEIGHT_RANGE.1,
                       "compactStart": COMPACT_START_HEIGHT},
            "header": BAR_HEIGHT,
            "row": ROW_HEIGHT,
            "columns": columns,
        },
        "settings": {
            "theme": {
                "light": settings_theme(false, false),
                "dark": settings_theme(true, false),
                "lightOpaque": settings_theme(false, true),
                "darkOpaque": settings_theme(true, true),
            },
            "window": [settings::SIZE.0, settings::SIZE.1],
            "minWindow": [settings::MIN_SIZE.0, settings::MIN_SIZE.1],
            "sidebar": settings::SIDEBAR,
        },
        "status": {"light": status(false), "dark": status(true), "darkLift": plain(DARK_LIFT)},
        "accent": accents,
        "ribbon": {"thickness": plain(defaults.ribbon_thickness),
                   "lengthScale": plain(defaults.ribbon_length_scale)},
    });
    let text = serde_json::to_string_pretty(&tokens).expect("tokens");
    std::fs::write(out.join("tokens.json"), text + "\n").expect("tokens.json");
}

fn panel_theme(dark: bool, increase_contrast: bool) -> Value {
    let display = Display {
        increase_contrast,
        ..Display::default()
    };
    let theme = panel::theme::Theme::new(dark, display, None);
    json!({
        "background": role(theme.background),
        "surface": role(theme.surface),
        "foreground": role(theme.foreground),
        "secondary": role(theme.secondary),
        "tertiary": role(theme.tertiary),
        "rule": role(theme.rule),
        "hover": role(theme.hover),
        "focus": role(theme.focus),
        "selected": role(theme.selected),
        "accent": role(theme.accent),
        "onAccent": role(theme.on_accent),
        "timestamp": role(theme.timestamp),
        "groupFill": role(theme.group_fill),
        "danger": role(theme.danger),
    })
}

fn settings_theme(dark: bool, opaque: bool) -> Value {
    let theme = settings::theme::Theme::new(dark, opaque);
    json!({
        "window": role(theme.window),
        "sidebar": role(theme.sidebar),
        "card": role(theme.card),
        "separator": role(theme.separator),
        "text": role(theme.text),
        "secondary": role(theme.secondary),
        "tertiary": role(theme.tertiary),
        "control": role(theme.control),
        "pressed": role(theme.pressed),
        "selection": role(theme.selection),
        "menu": role(theme.menu),
        "accent": role(theme.accent),
        "danger": role(theme.danger),
        "warning": role(theme.warning),
        "success": role(theme.success),
        "track": role(theme.track),
    })
}

/// `["#RRGGBB", opacity]`.
fn role(color: Rgba) -> Value {
    json!([hex(color), plain(color.a)])
}

fn hex(color: Rgba) -> String {
    let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}",
        channel(color.r),
        channel(color.g),
        channel(color.b)
    )
}

/// An f32 as the code writes it (to 3 decimals), not its binary neighbour.
fn plain(value: f32) -> f64 {
    (f64::from(value) * 1000.).round() / 1000.
}
