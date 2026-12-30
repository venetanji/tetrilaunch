#[cfg(any(target_os = "android", test))]
mod android;
mod art;
mod audio;
mod bench;
mod campaign;
mod draft;
mod fit_rooms;
mod haptics;
mod missions;
mod model;
mod native;
mod progression;
mod refit;
mod rules;
mod run;
mod save;
mod session;
mod sim;
#[cfg(feature = "steam")]
mod steam;
mod store;
mod tempo;

use model::*;
use session::{Action, Phase, Session};
use std::{collections::HashSet, sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode as Key, PhysicalKey},
    window::{Window, WindowId},
};

const STEP: f64 = 1. / 120.;
const SEED: u64 = 140;

// Decide before Steam can relaunch the executable or open account storage.
#[cfg(any(test, feature = "steam", not(target_os = "android")))]
fn disposable_flag(arg: &str) -> bool {
    matches!(
        arg,
        "--song-run" | "--practice" | "--no-save" | "--bench" | "--reference-refit"
    )
}

#[test]
fn disposable_launches_skip_steam_and_career_storage() {
    for arg in [
        "--song-run",
        "--practice",
        "--no-save",
        "--bench",
        "--reference-refit",
    ] {
        assert!(disposable_flag(arg), "{arg}");
    }
    for arg in ["--clock-run", "--windowed", "--seed", "--fps"] {
        assert!(!disposable_flag(arg), "{arg}");
    }
}

fn shift_seed() -> u32 {
    let mut args = std::env::args();
    let seed = if args.any(|s| s == "--seed") {
        args.next()
            .and_then(|n| n.parse().ok())
            .expect("--seed requires a 32-bit unsigned integer")
    } else {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u32
    };
    eprintln!("Shift seed {seed}");
    seed
}

pub struct GpuFrame<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub target: &'a wgpu::TextureView,
    content: [u32; 4],
    surface: [u32; 2],
}
const MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));
const RAIL: f32 = 168.;

fn viewport(width: u32, height: u32) -> [f32; 4] {
    field(width, height, false)
}

// Use the existing right letterbox first. On narrower phones shift the
// board left, then scale uniformly only when the whole rail won't fit.
fn field(width: u32, height: u32, rail: bool) -> [f32; 4] {
    let (w, h) = (width as f32, height as f32);
    let extra = if rail { RAIL } else { 0. };
    let s = (w / (1280. + extra)).min(h / 720.);
    let vw = (1280. * s).min(w);
    let vh = (720. * s).min(h);
    let left = ((w - vw) * 0.5).min(w - vw - extra * s).max(0.);
    [left, (h - vh) * 0.5, vw, vh]
}

// Fit within the usable rectangle first, then translate to drawable pixels.
// Rendering and inverse touch mapping must use the same offsets.
fn content_field([left, top, w, h]: [u32; 4], rail: bool) -> [f32; 4] {
    let [x, y, width, height] = field(w, h, rail);
    [x + left as f32, y + top as f32, width, height]
}

// Reflect the layout inside the safe area, preserving board coordinates
// and the original sling direction when a finger crosses onto the rail.
fn game_field(content: [u32; 4], rail: bool, left: bool) -> [f32; 4] {
    let mut board = content_field(content, rail);
    if rail && left {
        board[0] = content[0] as f32
            + (content[2] as f32 - board[2] - (board[0] - content[0] as f32)).max(0.);
    }
    board
}

// One cell of non-interactive machinery beyond the playable floor and wall.
// The home indicator may overlap that trim, never the HUD or a touch control.
const TRIM: f32 = 40.;
fn play_field([left, top, w, h]: [u32; 4], surface_h: u32, rail: bool, mirrored: bool) -> [f32; 4] {
    let (w, h) = (w as f32, h as f32);
    let side = if rail { RAIL } else { 0. };
    let bottom = surface_h.saturating_sub(top) as f32;
    let scale = (w / (1280. + TRIM + side))
        .min(h / 720.)
        .min(bottom / (720. + TRIM));
    let slack = (w - (1280. + TRIM + side) * scale).max(0.);
    let x = left as f32 + slack * 0.5 + if rail && mirrored { side * scale } else { 0. };
    let y = top as f32
        + ((bottom - (720. + TRIM) * scale) * 0.5)
            .min(h - 720. * scale)
            .max(0.);
    [x, y, 1280. * scale, 720. * scale]
}

#[test]
fn trim_shares_the_safe_margin_and_preserves_slot_centres() {
    for (width, height, left, right, bottom, rail) in [
        (1280, 720, 0, 0, 0, false),
        (1280, 800, 0, 0, 0, false),
        (1920, 1080, 0, 0, 0, false),
        (3840, 2160, 0, 0, 0, false),
        (2376, 1080, 120, 0, 48, true),
        (2556, 1179, 177, 177, 63, true),
        (1920, 1080, 0, 144, 95, true),
        (1920, 1080, 0, 0, 0, true),
    ] {
        let content = [left, 0, width - left - right, height - bottom];
        for mirrored in [false, true] {
            let field @ [x, y, w, h] = play_field(content, height, rail, mirrored);
            let scale = w / 1280.;
            let buttons = if rail { RAIL * scale } else { 0. };
            assert!(x - if mirrored { buttons } else { 0. } >= left as f32 - 0.01);
            assert!(
                x + w + TRIM * scale + if mirrored { 0. } else { buttons }
                    <= (width - right) as f32 + 0.01
            );
            assert!(y + h <= (height - bottom) as f32 + 0.01);
            assert!(y + h + TRIM * scale <= height as f32 + 0.01);
            let [u, v] = field_point(field, x + w - 20. * scale, y + h - 20. * scale);
            assert!((u - 1260.).abs() < 0.01 && (v - 700.).abs() < 0.01);
            if rail {
                let center = if mirrored {
                    x - buttons * 0.5
                } else {
                    x + w + TRIM * scale + buttons * 0.5
                };
                let [u, v] = field_point(field, center, y + 356. * scale);
                let logical = if mirrored { u + 1280. + RAIL } else { u - TRIM };
                assert_eq!(art::touch_command(logical, v), Some(1));
            }
        }
    }
}

#[test]
fn left_rail_respects_asymmetric_safe_insets_and_preserves_drag_distance() {
    for usable in [
        [177, 0, 2379, 1116],
        [0, 0, 2379, 1116],
        [48, 30, 1223, 708],
    ] {
        let board @ [x, y, w, _] = game_field(usable, true, true);
        let scale = w / 1280.;
        assert!(x - RAIL * scale >= usable[0] as f32 - 0.001);
        assert!(x + w <= (usable[0] + usable[2]) as f32 + 0.001);
        let at = field_point(board, x - 0.5 * RAIL * scale, y + 356. * scale);
        assert!((at[0] + RAIL / 2.).abs() < 0.001);
        assert_eq!(art::touch_command(at[0] + 1280. + RAIL, at[1]), Some(1));
        assert_eq!(
            game_field(usable, false, true),
            content_field(usable, false)
        );
    }
}
#[test]
fn iphone_cutout_and_home_indicator_stay_clear_in_both_orientations() {
    for (left, right) in [(177, 177), (0, 177), (177, 0)] {
        for rail in [false, true] {
            let usable = [left, 0, 2556 - left - right, 1179 - 63];
            let bounds @ [x, y, w, h] = content_field(usable, rail);
            let scale = w / 1280.;
            let end = if rail { 1280. + RAIL } else { 1280. };
            assert!(x >= left as f32 && y >= 0. && y + h <= 1116.001);
            assert!(x + end * scale <= (2556 - right) as f32 + 0.001);
            let center = end - RAIL / 2.;
            let [u, v] = field_point(bounds, x + center * scale, y + h / 2.);
            assert!((u - center).abs() < 0.01 && (v - 360.).abs() < 0.01);
        }
    }
}

fn field_point([left, top, w, h]: [f32; 4], x: f32, y: f32) -> [f32; 2] {
    [(x - left) * 1280. / w, (y - top) * 720. / h]
}

fn world_point(width: u32, height: u32, x: f32, y: f32) -> [f32; 2] {
    field_point(viewport(width, height), x, y)
}

#[test]
fn right_rail_never_covers_the_field_or_clips_on_a_phone() {
    for (w, h) in [
        (2376, 1080),
        (1280, 720),
        (1136, 640),
        (2048, 1536),
        (2556, 1179),
    ] {
        let bounds @ [x, y, width, height] = field(w, h, true);
        let scale = width / 1280.;
        assert!(x >= 0. && x + width + RAIL * scale <= w as f32 + 0.001);
        assert!((height / 720. - scale).abs() < 0.0001);
        let [u, v] = field_point(bounds, x + width + RAIL * 0.5 * scale, y + height / 2.);
        assert!((u - 1364.).abs() < 0.01 && (v - 360.).abs() < 0.01);
    }
    assert_eq!(field(2376, 1080, true), [204., 0., 1920., 1080.]);
}

// During UIKit scene attachment a landscape iPhone can report its portrait
// camera and home margins against landscape bounds. Only correct that shape.
// Retain the home margin and reserve the camera margin at either short edge.
#[cfg(any(target_os = "ios", test))]
fn ios_content(w: u32, h: u32, safe: [u32; 4]) -> [u32; 4] {
    let [x, y, width, height] = safe;
    let bottom = h.saturating_sub(y + height);
    if w > 2 * h && x == 0 && width == w && y > h / 10 && y > bottom && bottom > 0 {
        [y, 0, w - 2 * y, h - bottom]
    } else {
        safe
    }
}

#[test]
fn landscape_scene_uses_the_camera_margin_on_the_sides() {
    let stale = [0, 186, 2622, 918];
    let fixed = ios_content(2622, 1206, stale);
    assert_eq!(fixed, [186, 0, 2250, 1104]);
    let phone = [186, 0, 2250, 1146];
    for mirrored in [false, true] {
        let [x, y, w, h] = play_field(fixed, 1206, true, mirrored);
        let [_, _, normal_w, normal_h] = play_field(phone, 1206, true, mirrored);
        assert_eq!((w, h), (normal_w, normal_h));
        assert!(x >= 186. && x + w <= 2436. && y + h <= 1104.);
    }
    assert_eq!(ios_content(2622, 1206, phone), phone);
    let tablet = [0, 48, 2752, 1976];
    assert_eq!(ios_content(2752, 2064, tablet), tablet);
    let banner = [0, 60, 2622, 1086];
    assert_eq!(ios_content(2622, 1206, banner), banner);
}

struct Display {
    #[cfg(target_os = "ios")]
    presented: bool,
    #[cfg(target_os = "android")]
    insets: android::Insets,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    art: art::Art,
}
impl Display {
    fn content(&self) -> [u32; 4] {
        let (w, h) = (self.config.width, self.config.height);
        #[cfg(target_os = "ios")]
        {
            // winit 0.30 reports UIKit's safe area in physical screen pixels
            // through inner_* while Resized and touches cover the whole view.
            // Insets can change even without a change to the drawable size.
            let window = &self.window;
            if let (Ok(inner), Ok(outer)) = (window.inner_position(), window.outer_position()) {
                let size = window.inner_size();
                let x = (inner.x - outer.x).max(0) as u32;
                let y = (inner.y - outer.y).max(0) as u32;
                if size.width > 0
                    && size.height > 0
                    && size.width <= w.saturating_sub(x)
                    && size.height <= h.saturating_sub(y)
                {
                    return ios_content(w, h, [x, y, size.width, size.height]);
                }
            }
        }
        #[cfg(target_os = "android")]
        {
            self.insets.content(w, h)
        }
        #[cfg(not(target_os = "android"))]
        {
            [0, 0, w, h]
        }
    }

    async fn new(el: &ActiveEventLoop, benchmark: bool) -> Self {
        let fullscreen = std::env::args().any(|a| a == "--fullscreen")
            || (!benchmark && cfg!(windows) && !std::env::args().any(|a| a == "--windowed"));
        let attributes = Window::default_attributes()
            .with_title("Tetrilaunch  /  Native Bay")
            .with_fullscreen(fullscreen.then_some(winit::window::Fullscreen::Borderless(None)))
            .with_resizable(!benchmark);
        // Gamescope can keep the first X11 surface and upscale it. Request
        // the physical output immediately instead of waiting for a resize.
        // UIKit and Android own their surfaces, including Retina scaling.
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let attributes = if fullscreen {
            match el
                .primary_monitor()
                .or_else(|| el.available_monitors().next())
            {
                Some(display) => attributes.with_inner_size(display.size()),
                None => attributes,
            }
        } else {
            attributes.with_inner_size(winit::dpi::PhysicalSize::new(1280, 720))
        };
        #[cfg(target_os = "ios")]
        let attributes = {
            use winit::platform::ios::{ValidOrientations, WindowAttributesExtIOS};
            attributes
                .with_valid_orientations(ValidOrientations::Landscape)
                .with_prefers_status_bar_hidden(true)
        };
        let window = Arc::new(el.create_window(attributes).unwrap());
        #[cfg(target_os = "ios")]
        {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            extern "C" {
                fn tetrilaunch_attach_view(view: *mut std::ffi::c_void);
            }
            let RawWindowHandle::UiKit(handle) = window.window_handle().unwrap().as_raw() else {
                unreachable!("iOS requires a UIKit window");
            };
            // winit 0.30 creates a screen-based window. Bind that exact view to
            // the game scene on the main thread before sizing the Metal surface.
            // SAFETY: window owns this UIView for the entire synchronous call.
            unsafe { tetrilaunch_attach_view(handle.ui_view.as_ptr()) };
        }
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::from_env_or_default());
        let surface = instance.create_surface(window.clone()).unwrap();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .expect("No compatible native graphics adapter");
        let (device, queue) = adapter
            .request_device(&Default::default(), None)
            .await
            .unwrap();
        #[cfg(target_os = "ios")]
        let size = window.outer_size();
        #[cfg(not(target_os = "ios"))]
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .unwrap();
        let caps = surface.get_capabilities(&adapter);
        config.format = caps
            .formats
            .into_iter()
            .find(|f| f.is_srgb())
            .unwrap_or(config.format);
        use wgpu::PresentMode::*;
        config.present_mode = if benchmark {
            [Immediate, Mailbox, Fifo]
                .into_iter()
                .find(|m| caps.present_modes.contains(m))
                .unwrap()
        } else {
            Fifo
        };
        println!(
            "{:?} {:?} {:?} refresh_mHz={:?}",
            adapter.get_info(),
            size,
            config.present_mode,
            window
                .current_monitor()
                .and_then(|m| m.refresh_rate_millihertz())
        );
        surface.configure(&device, &config);
        let art = art::Art::new(&device, &queue, config.format);
        Self {
            #[cfg(target_os = "android")]
            insets: android::read(el),
            #[cfg(target_os = "ios")]
            presented: false,
            window,
            surface,
            device,
            queue,
            config,
            art,
        }
    }
    fn draw(&mut self, frame: wgpu::SurfaceTexture, scene: &Scene, view: &View, events: &[Event]) {
        let target = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let content = self.content();
        self.art.draw(
            GpuFrame {
                device: &self.device,
                queue: &self.queue,
                encoder: &mut encoder,
                target: &target,
                content,
                surface: [self.config.width, self.config.height],
            },
            scene,
            view,
            events,
        );
        self.queue.submit([encoder.finish()]);
        frame.present();
        #[cfg(target_os = "ios")]
        if !self.presented {
            self.presented = true;
            eprintln!(
                "Tetrilaunch presented first frame {}x{} px",
                self.config.width, self.config.height
            );
        }
    }

    fn pause_on_window_loss(&self) -> bool {
        // Moving winit's window to its UIKit scene can briefly resign its key
        // status during startup. A real app suspension still pauses immediately.
        #[cfg(target_os = "ios")]
        if !self.presented {
            return false;
        }
        true
    }
}
const DIGITS: [Key; 10] = [
    Key::Digit1,
    Key::Digit2,
    Key::Digit3,
    Key::Digit4,
    Key::Digit5,
    Key::Digit6,
    Key::Digit7,
    Key::Digit8,
    Key::Digit9,
    Key::Digit0,
];
fn on_console(x: f32, y: f32) -> bool {
    (x < 590. && y >= 376.) || ((193.0..587.).contains(&x) && y >= 351.)
}
fn button(x: f32, y: f32, building: bool) -> Option<Key> {
    if building {
        if (107.0..153.).contains(&y) {
            if (826.0..878.).contains(&x) {
                return Some(Key::ArrowLeft);
            }
            if (1044.0..1096.).contains(&x) {
                return Some(Key::ArrowRight);
            }
        }
        if (242.0..542.).contains(&y) && (154.0..1126.).contains(&x) {
            let i = ((y - 242.) / 60.) as usize + if x >= 640. { 5 } else { 0 };
            return Some(DIGITS[i]);
        }
        if (562.0..625.).contains(&y) && (154.0..1126.).contains(&x) {
            return Some(if x < 455. {
                Key::Escape
            } else if x < 790. {
                Key::KeyN
            } else {
                Key::Enter
            });
        }
        return None;
    }
    let keys = [
        Key::Tab,
        Key::KeyQ,
        Key::KeyE,
        Key::KeyB,
        Key::KeyX,
        Key::KeyP,
    ];
    art::control_at(x, y).map(|i| keys[i])
}

// Keep the click that opened a bay associated with its original control until
// the player leaves it or makes a visible aiming gesture. Time alone cannot
// distinguish a second menu click from a shot.
#[derive(Clone, Copy)]
enum LaunchControl {
    Campaign(Phase, Action),
    Practice(Key),
}
#[derive(Clone, Copy)]
struct LaunchClick {
    control: LaunchControl,
    point: [f32; 2],
}
impl LaunchClick {
    fn still_on_control(self, [x, y]: [f32; 2]) -> bool {
        let on_control = match self.control {
            LaunchControl::Campaign(phase, action) => art::menu_click(phase, x, y) == Some(action),
            LaunchControl::Practice(key) => button(x, y, true) == Some(key),
        };
        on_control && (x - self.point[0]).hypot(y - self.point[1]) < 8.
    }
}

fn accept_pointer(launch: &mut Option<LaunchClick>, point: [f32; 2]) -> bool {
    *launch = launch.filter(|click| click.still_on_control(point));
    launch.is_none()
}

fn actionable_key(
    held: &mut HashSet<Key>,
    key: Key,
    state: ElementState,
    repeat: bool,
    synthetic: bool,
) -> bool {
    if !state.is_pressed() {
        held.remove(&key);
        return false;
    }
    !synthetic && !repeat && held.insert(key)
}

struct Game {
    build: Build,
    was_paused: bool,
    sim: sim::Sim,
    audio: audio::Audio,
    view: View,
    events: Vec<Event>,
    last: Instant,
    carry: f64,
    started: bool,
    menu_clicks_after: Instant,
    launch_click: Option<LaunchClick>,
    held: HashSet<Key>,
}
impl Game {
    fn new() -> Self {
        let session =
            (!std::env::args().any(|a| a == "--practice")).then(|| Session::new(shift_seed()));
        Self {
            build: Build {
                mods: [false; 10],
                tier: sim::DEFAULT_TIER,
            },
            was_paused: false,
            started: session.is_none(),
            menu_clicks_after: Instant::now(),
            launch_click: None,
            sim: if let Some(s) = session {
                sim::Sim::from_config(s.run.seed, &s.run.config())
            } else {
                sim::Sim::configured(SEED, [false; 10], sim::DEFAULT_TIER)
            },
            audio: audio::Audio::new(),
            view: View {
                practice_track: usize::from(sim::DEFAULT_TIER - 1),
                session,
                pointer: None,
                hovered: None,
                draft: None,
                paused: false,
                muted: false,
                fx: true,
                time: 0.,
                beat: Beat::default(),
            },
            events: vec![],
            last: Instant::now(),
            carry: 0.,
            held: HashSet::new(),
        }
    }
    fn restart(&mut self, display: &mut Display) {
        self.sim = if let Some(s) = self.view.session {
            sim::Sim::from_config(s.run.seed, &s.run.config())
        } else {
            sim::Sim::configured(SEED, self.build.mods, self.build.tier)
        };
        self.started = self.view.session.is_none();
        self.view.hovered = None;
        self.view.pointer = None;
        self.launch_click = None;
        self.events.clear();
        self.carry = 0.;
        self.view.time = 0.;
        self.view.draft = None;
        display.art.reset();
        self.pause(false);
    }
    fn intermission(&self) -> bool {
        self.view.session.is_some_and(|s| s.phase != Phase::Playing)
    }
    fn choose(&mut self, action: Action, d: &mut Display) {
        let Some(s) = &mut self.view.session else {
            return;
        };
        let old = s.phase;
        let launch = s.dispatch(action, self.view.time);
        if launch {
            if action == Action::New {
                s.run.seed = shift_seed();
            }
            self.restart(d);
        } else if old == s.phase {
            return;
        }
        let cue = match (old, action) {
            (Phase::Refit(1..), Action::Confirm) => Cue::Mount,
            (_, Action::Confirm | Action::New | Action::Retry) => Cue::Accept,
            _ => Cue::Pick,
        };
        self.events.push(Event::Sound(cue));
    }
    fn action(&mut self, k: Key, d: &mut Display, el: &ActiveEventLoop) {
        use Key::*;
        if let Some(mut draft) = self.view.draft {
            match k {
                Escape | Tab => {
                    self.view.draft = None;
                    self.pause(self.was_paused);
                }
                KeyN => {
                    self.view.session = Some(Session::new(shift_seed()));
                    self.restart(d);
                }
                ArrowLeft | ArrowRight => {
                    draft.tier = if k == ArrowLeft {
                        (draft.tier - 1).max(1)
                    } else {
                        (draft.tier + 1).min(10)
                    };
                    self.view.draft = Some(draft);
                }
                Enter => {
                    self.view.session = None;
                    self.view.practice_track = usize::from(draft.tier - 1);
                    self.build = draft;
                    self.restart(d);
                }
                _ => {
                    if let Some(i) = DIGITS.iter().position(|&x| x == k) {
                        draft.mods[i] = !draft.mods[i];
                        self.view.draft = Some(draft);
                    }
                }
            }
            return;
        }
        match k {
            Escape => el.exit(),
            Tab => {
                self.was_paused = self.view.paused;
                self.pause(true);
                self.view.draft = Some(self.build);
            }
            F11 => d.window.set_fullscreen(if d.window.fullscreen().is_some() {
                None
            } else {
                Some(winit::window::Fullscreen::Borderless(None))
            }),
            KeyP => self.pause(!self.view.paused),
            KeyF => self.view.fx = !self.view.fx,
            KeyM => self.view.muted = !self.view.muted,
            _ if self.intermission() => {
                if !self.view.paused {
                    if let Some(action) = art::menu_key(self.view.session.unwrap().phase, k) {
                        self.choose(action, d);
                    }
                }
            }
            KeyR => self.restart(d),
            _ if self.view.paused => (),
            PageUp | PageDown if self.view.session.is_none() && !self.sim.scene().over => {
                let n = audio::TRACK_NAMES.len();
                let step = if k == PageUp { n - 1 } else { 1 };
                self.view.practice_track = (self.view.practice_track + step) % n;
            }
            Space => self.fire(),
            KeyQ => self.sim.rotate(),
            KeyC if self.view.session.is_none() => self.sim.cycle_finish(),
            KeyE => {
                for _ in 0..3 {
                    self.sim.rotate()
                }
            }
            KeyX if self.view.session.is_none() => self.events.extend(self.sim.toggle_bomb()),
            KeyB if self.view.session.is_none() => self.events.extend(self.sim.bond()),
            _ => (),
        }
    }
    fn fire(&mut self) {
        if !self.view.paused && !self.intermission() {
            if let Some(event) = self.sim.fire() {
                self.started = true;
                self.events.push(event);
            }
        }
    }
    fn pause(&mut self, paused: bool) {
        self.view.paused = paused;
        self.held.clear();
        self.last = Instant::now();
        self.audio.update(paused, self.view.muted, &[]);
    }
    fn frame(&mut self, display: &mut Display, frame: wgpu::SurfaceTexture) {
        let now = Instant::now();
        if !self.view.paused {
            self.carry += (now - self.last).as_secs_f64().min(0.1);
            let down = |k| u8::from(self.held.contains(&k)) as f32;
            let angle = down(Key::ArrowDown) - down(Key::ArrowUp);
            let power = down(Key::ArrowRight) - down(Key::ArrowLeft);
            while self.carry >= STEP {
                if !self.intermission() {
                    if angle != 0. || power != 0. {
                        self.launch_click = None;
                        self.sim.trim(angle * 0.0175, power * 0.01);
                    }
                    if self.started {
                        self.events.extend(self.sim.step());
                    }
                }
                self.view.time += STEP as f32;
                self.carry -= STEP;
            }
        }
        self.last = now;
        let scene = self.sim.render_scene((self.carry / STEP) as f32);
        if scene.over && !self.intermission() {
            if let Some(s) = &mut self.view.session {
                s.observe(&scene, self.view.time);
                self.held.clear();
                self.view.pointer = None;
                self.menu_clicks_after = now + std::time::Duration::from_millis(280);
            }
        }
        self.audio.route(&scene, &self.view);
        self.view.beat = self
            .audio
            .update(self.view.paused, self.view.muted, &self.events);
        display.draw(frame, &scene, &self.view, &self.events);
        self.events.clear();
    }
}
#[derive(Default)]
struct App {
    #[cfg(target_os = "ios")]
    next_frame: Option<Instant>,
    display: Option<Display>,
    native: Option<native::Native>,
    game: Option<Game>,
    benchmark: Option<bench::Trial>,
    pacing: Option<bench::Pacing>,
    paused_on_map: bool,
    suspended: bool,
    inside: bool,
    cursor: [f32; 2],
}
// UIKit may coalesce a request made inside drawRect with the draw that
// is already in progress. Give Metal its own wake deadline. Early wakes
// (including continuous touch input) neither advance nor postpone it.
#[cfg(any(target_os = "ios", test))]
fn ios_frame_due(next: &mut Option<Instant>, now: Instant, active: bool) -> bool {
    if !active {
        *next = None;
        return false;
    }
    let due = next.unwrap_or(now);
    if now < due {
        return false;
    }
    let step = std::time::Duration::from_nanos(1_000_000_000 / 60);
    // Maintain cadence, but skip missed frames after a slow draw.
    *next = Some(if due + step <= now {
        now + step
    } else {
        due + step
    });
    true
}

#[test]
fn iphone_deadlines_continue_without_input_and_sleep_on_suspend() {
    let mut deadline = None;
    let now = Instant::now();
    assert!(ios_frame_due(&mut deadline, now, true));
    for _ in 0..180 {
        let wake = deadline.unwrap();
        assert!(!ios_frame_due(
            &mut deadline,
            wake - std::time::Duration::from_millis(2),
            true
        ));
        assert_eq!(deadline, Some(wake));
        assert!(ios_frame_due(&mut deadline, wake, true));
        assert!(deadline.unwrap() > wake);
    }
    let late = now + std::time::Duration::from_secs(6);
    assert!(ios_frame_due(&mut deadline, late, true));
    assert!(!ios_frame_due(&mut deadline, late, true));
    assert!(!ios_frame_due(&mut deadline, late, false));
    assert_eq!(deadline, None);
    assert!(ios_frame_due(&mut deadline, late, true));
}

impl ApplicationHandler for App {
    #[cfg(target_os = "ios")]
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        use winit::event_loop::ControlFlow;
        if let (Some(game), Some(display)) = (&mut self.native, &mut self.display) {
            if ios_frame_due(&mut self.next_frame, Instant::now(), game.active_surface()) {
                game.present(display, el, &mut self.pacing);
            }
            el.set_control_flow(
                self.next_frame
                    .map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
            );
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    fn suspended(&mut self, _: &ActiveEventLoop) {
        if let (Some(n), Some(d)) = (&mut self.native, &mut self.display) {
            n.background(d);
        }
        // Android invalidates the native window before the callback returns.
        // Keep career, simulation and playback state across surface changes.
        #[cfg(target_os = "android")]
        {
            self.display = None;
        }
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        if let Some(n) = &mut self.native {
            n.foreground();
            if let Some(d) = &self.display {
                d.window.request_redraw();
            }
        }
        if self.display.is_some() {
            return;
        }
        if self.benchmark.is_none() && self.native.is_none() && self.game.is_none() {
            if std::env::args().any(|s| s == "--reference-refit") {
                self.game = Some(Game::new());
            } else {
                match native::Native::new(el) {
                    Ok(game) => self.native = Some(game),
                    Err(e) => {
                        eprintln!("Cannot open native career: {e}");
                        el.exit();
                        return;
                    }
                }
            }
        }
        // Steam must initialize before the graphics device for the overlay.
        let display = pollster::block_on(Display::new(el, self.benchmark.is_some()));
        display.window.request_redraw();
        self.display = Some(display);
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(d) = &mut self.display else { return };
        // Read Android system geometry only at layout transitions. Keep
        // platform calls out of the frame loop and the touch path.
        #[cfg(target_os = "android")]
        if matches!(
            event,
            WindowEvent::Resized(_)
                | WindowEvent::Focused(true)
                | WindowEvent::ScaleFactorChanged { .. }
        ) {
            d.insets = android::read(el);
        }
        if let Some(trial) = &mut self.benchmark {
            match event {
                WindowEvent::CloseRequested => el.exit(),
                WindowEvent::Resized(s)
                    if (s.width, s.height) != (d.config.width, d.config.height) =>
                {
                    panic!("Resize invalidates benchmark")
                }
                WindowEvent::RedrawRequested => {
                    if trial.frame(d) {
                        el.exit();
                    } else {
                        d.window.request_redraw();
                    }
                }
                _ => (),
            }
            return;
        }
        if let Some(native) = &mut self.native {
            native.event(d, el, event, &mut self.pacing);
            return;
        }
        let g = self.game.as_mut().unwrap();
        match event {
            WindowEvent::CloseRequested => el.exit(),
            // X11 can alternate focus while mapping the fullscreen window.
            // Only undo an automatic pause before play has even started.
            WindowEvent::Focused(false) => {
                if !g.view.paused {
                    self.paused_on_map = g.view.time == 0.;
                    g.pause(true);
                    d.window.request_redraw();
                }
            }
            WindowEvent::Focused(true) if std::mem::take(&mut self.paused_on_map) => {
                g.pause(false);
                d.window.request_redraw();
            }
            WindowEvent::Resized(s) => {
                if let Some(stats) = &mut self.pacing {
                    stats.reset();
                }
                self.inside = false;
                g.view.hovered = None;
                g.view.pointer = None;
                self.suspended = s.width == 0 || s.height == 0;
                if !self.suspended {
                    d.config.width = s.width;
                    d.config.height = s.height;
                    d.surface.configure(&d.device, &d.config);
                    d.window.request_redraw();
                } else {
                    g.pause(true);
                }
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                let PhysicalKey::Code(k) = event.physical_key else {
                    return;
                };
                if !actionable_key(&mut g.held, k, event.state, event.repeat, is_synthetic) {
                    return;
                }
                g.action(k, d, el);
                d.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let [px, py] = world_point(
                    d.config.width,
                    d.config.height,
                    position.x as f32,
                    position.y as f32,
                );
                self.inside = (0.0..=1280.).contains(&px) && (0.0..=720.).contains(&py);
                self.cursor = [px, py];
                let aimed = accept_pointer(&mut g.launch_click, self.cursor);
                g.view.pointer = Some([px, py]);
                g.view.hovered = art::control_at(px, py);
                if self.inside
                    && aimed
                    && !g.intermission()
                    && !g.view.paused
                    && !on_console(px, py)
                    && button(px, py, false).is_none()
                {
                    g.sim.aim(px, py);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                g.launch_click = None;
                self.inside = false;
                g.view.hovered = None;
                g.view.pointer = None;
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } if self.inside => {
                let [x, y] = self.cursor;
                let receipt = g.view.draft.is_none() && g.intermission();
                if !receipt
                    && g.view.draft.is_none()
                    && !accept_pointer(&mut g.launch_click, self.cursor)
                {
                    return;
                }
                if receipt {
                    let phase = g.view.session.unwrap().phase;
                    if Instant::now() < g.menu_clicks_after {
                        return;
                    }
                    if g.view.paused {
                        g.pause(false);
                    } else if let Some(action) = art::menu_click(phase, x, y) {
                        g.choose(action, d);
                        if !g.intermission() {
                            g.launch_click = Some(LaunchClick {
                                control: LaunchControl::Campaign(phase, action),
                                point: self.cursor,
                            });
                        }
                    }
                    d.window.request_redraw();
                } else if let Some(key) = button(x, y, g.view.draft.is_some()) {
                    let from_workshop =
                        g.view.draft.is_some() && matches!(key, Key::Enter | Key::KeyN);
                    g.action(key, d, el);
                    if from_workshop {
                        g.launch_click = Some(LaunchClick {
                            control: LaunchControl::Practice(key),
                            point: self.cursor,
                        });
                    }
                    d.window.request_redraw();
                } else if !on_console(x, y) {
                    // CursorMoved and keyboard trims already drew the guide. A click
                    // at an old menu coordinate must fire along that same path.
                    g.fire();
                }
            }
            WindowEvent::RedrawRequested => {
                if self.suspended {
                    return;
                }
                match d.surface.get_current_texture() {
                    Ok(frame) => {
                        g.frame(d, frame);
                        // The paused bay is static. Input, resize or expose
                        // will request another frame when needed.
                        if !g.view.paused {
                            d.window.request_redraw();
                        }
                        if let Some(stats) = &mut self.pacing {
                            if g.view.paused {
                                stats.reset();
                            } else {
                                stats.presented(d);
                            }
                        }
                    }
                    Err(wgpu::SurfaceError::OutOfMemory) => el.exit(),
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                        d.surface.configure(&d.device, &d.config);
                        d.window.request_redraw();
                    }
                    Err(e) => {
                        eprintln!("Skipped frame {e}");
                        d.window.request_redraw();
                    }
                }
            }
            _ => (),
        }
    }
}
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn main() {
    #[cfg(feature = "steam")]
    if steam::restart() {
        return;
    }
    launch(EventLoop::new().unwrap());
}

fn launch(event_loop: EventLoop<()>) {
    let mut app = App {
        pacing: std::env::args()
            .any(|a| a == "--fps")
            .then(bench::Pacing::default),
        benchmark: std::env::args()
            .any(|a| a == "--bench")
            .then(|| bench::Trial::new(None)),
        ..Default::default()
    };
    event_loop.run_app(&mut app).unwrap();
}

#[test]
fn native_resolution_keeps_aim_and_menus_aligned() {
    for (w, h, scale, x, y) in [
        (1280, 720, 1., 0., 0.),
        (1920, 1080, 1.5, 0., 0.),
        (2560, 1440, 2., 0., 0.),
        (3840, 2160, 3., 0., 0.),
        (3440, 1440, 2., 440., 0.),
        (1920, 1200, 1.5, 0., 60.),
    ] {
        assert_eq!(viewport(w, h), [x, y, 1280. * scale, 720. * scale]);
        for [a, b] in [
            [0., 0.],
            [640., 360.],
            [1004., 255.],
            [1120., 700.],
            [1280., 720.],
        ] {
            assert_eq!(world_point(w, h, x + a * scale, y + b * scale), [a, b]);
        }
        assert!(world_point(w, h, x - 1., y)[0] < 0.);
    }
}

#[test]
fn viewport_stays_inside_surface() {
    for (width, height) in [(1280, 506), (1, 1), (1024, 768), (1920, 1080), (3840, 1600)] {
        let [x, y, w, h] = viewport(width, height);
        assert!(x >= 0. && y >= 0.);
        assert!(x + w <= width as f32 && y + h <= height as f32);
        assert!((w / h - 16. / 9.).abs() < 1e-5);
    }
}

#[test]
fn pile_is_aimable_and_console_icons_are_clickable() {
    for x in [1220., 1260.] {
        for y in (20..720).step_by(40) {
            assert_eq!(button(x, y as f32, false), None);
        }
    }
    for (x, key) in [
        (66., Key::Tab),
        (150., Key::KeyQ),
        (218., Key::KeyE),
        (300., Key::KeyB),
        (368., Key::KeyX),
        (452., Key::KeyP),
    ] {
        assert_eq!(button(x, 586., false), Some(key));
        assert!(on_console(x, 586.));
        assert_eq!(button(x, 650., false), None);
    }
    assert_eq!(button(852., 130., true), Some(Key::ArrowLeft));
    assert_eq!(button(1070., 130., true), Some(Key::ArrowRight));
    assert_eq!(button(1070., 130., false), None);
    assert_eq!(button(256., 586., false), None);
    assert_eq!(button(520., 586., false), None);
}

#[test]
fn focus_replayed_keys_never_dispatch_and_their_releases_clear_held_state() {
    let mut held = HashSet::new();
    for key in [Key::Tab, Key::KeyP, Key::KeyR, Key::Space, Key::ArrowRight] {
        assert!(!actionable_key(
            &mut held,
            key,
            ElementState::Pressed,
            false,
            true
        ));
        assert!(!held.contains(&key));
        assert!(actionable_key(
            &mut held,
            key,
            ElementState::Pressed,
            false,
            false
        ));
        assert!(!actionable_key(
            &mut held,
            key,
            ElementState::Pressed,
            true,
            false
        ));
        assert!(!actionable_key(
            &mut held,
            key,
            ElementState::Released,
            false,
            true
        ));
        assert!(!held.contains(&key));
        assert!(actionable_key(
            &mut held,
            key,
            ElementState::Pressed,
            false,
            false
        ));
    }
}
