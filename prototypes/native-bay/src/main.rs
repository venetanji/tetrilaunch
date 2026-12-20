mod art;
mod audio;
mod bench;
mod model;
mod sim;

use model::*;
use std::{collections::HashSet, sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode as Key, PhysicalKey},
    window::{Window, WindowId},
};

const STEP: f64 = 1. / 120.;
const SEED: u64 = 140;

pub struct GpuFrame<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub target: &'a wgpu::TextureView,
    pub width: u32,
    pub height: u32,
}
fn viewport(width: u32, height: u32) -> [f32; 4] {
    let (w, h) = (width as f32, height as f32);
    let s = (w / 1280.).min(h / 720.);
    let vw = (1280. * s).min(w);
    let vh = (720. * s).min(h);
    [(w - vw) * 0.5, (h - vh) * 0.5, vw, vh]
}

struct Display {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    art: art::Art,
}
impl Display {
    async fn new(el: &ActiveEventLoop, benchmark: bool) -> Self {
        let fullscreen = (!benchmark && std::env::args().any(|a| a == "--fullscreen"))
            .then_some(winit::window::Fullscreen::Borderless(None));
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title("Tetrilaunch  /  Native Bay")
                    .with_inner_size(PhysicalSize::new(1280, 720))
                    .with_fullscreen(fullscreen)
                    .with_resizable(!benchmark),
            )
            .unwrap(),
        );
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
        self.art.draw(
            GpuFrame {
                device: &self.device,
                queue: &self.queue,
                encoder: &mut encoder,
                target: &target,
                width: self.config.width,
                height: self.config.height,
            },
            scene,
            view,
            events,
        );
        self.queue.submit([encoder.finish()]);
        frame.present();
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
            return Some(if x < 640. { Key::Escape } else { Key::Enter });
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
        Key::F11,
    ];
    art::control_at(x, y).map(|i| keys[i])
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
    held: HashSet<Key>,
}
impl Game {
    fn new() -> Self {
        Self {
            build: Build {
                mods: [false; 10],
                tier: sim::DEFAULT_TIER,
            },
            was_paused: false,
            sim: sim::Sim::configured(SEED, [false; 10], sim::DEFAULT_TIER),
            audio: audio::Audio::new(),
            view: View {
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
        self.sim = sim::Sim::configured(SEED, self.build.mods, self.build.tier);
        self.events.clear();
        self.carry = 0.;
        self.view.time = 0.;
        self.view.draft = None;
        display.art.reset();
        self.pause(false);
    }
    fn action(&mut self, k: Key, d: &mut Display, el: &ActiveEventLoop) {
        use Key::*;
        if let Some(mut draft) = self.view.draft {
            match k {
                Escape | Tab => {
                    self.view.draft = None;
                    self.pause(self.was_paused);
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
            KeyR => self.restart(d),
            _ if self.view.paused => (),
            Space => self.fire(),
            KeyQ => self.sim.rotate(),
            KeyE => {
                for _ in 0..3 {
                    self.sim.rotate()
                }
            }
            KeyX => self.events.extend(self.sim.toggle_bomb()),
            KeyB => self.events.extend(self.sim.bond()),
            _ => (),
        }
    }
    fn fire(&mut self) {
        if !self.view.paused {
            self.events.extend(self.sim.fire());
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
                if angle != 0. || power != 0. {
                    self.sim.trim(angle * 0.0175, power * 0.01);
                }
                self.events.extend(self.sim.step());
                self.view.time += STEP as f32;
                self.carry -= STEP;
            }
        }
        self.last = now;
        self.view.beat = self
            .audio
            .update(self.view.paused, self.view.muted, &self.events);
        let scene = self.sim.render_scene((self.carry / STEP) as f32);
        display.draw(frame, &scene, &self.view, &self.events);
        self.events.clear();
    }
}
#[derive(Default)]
struct App {
    display: Option<Display>,
    game: Option<Game>,
    benchmark: Option<bench::Trial>,
    pacing: Option<bench::Pacing>,
    paused_on_map: bool,
    suspended: bool,
    inside: bool,
    cursor: [f32; 2],
}
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.display.is_some() {
            return;
        }
        let display = pollster::block_on(Display::new(el, self.benchmark.is_some()));
        if self.benchmark.is_none() {
            self.game = Some(Game::new());
        }
        display.window.request_redraw();
        self.display = Some(display);
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(d) = &mut self.display else { return };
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
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(k) = event.physical_key else {
                    return;
                };
                if !event.state.is_pressed() {
                    g.held.remove(&k);
                    return;
                }
                if event.repeat {
                    return;
                }
                g.held.insert(k);
                g.action(k, d, el);
                d.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let [x, y, w, h] = viewport(d.config.width, d.config.height);
                let px = (position.x as f32 - x) * 1280. / w;
                let py = (position.y as f32 - y) * 720. / h;
                self.inside = (0.0..=1280.).contains(&px) && (0.0..=720.).contains(&py);
                self.cursor = [px, py];
                g.view.hovered = art::control_at(px, py);
                if self.inside
                    && !g.view.paused
                    && !on_console(px, py)
                    && button(px, py, false).is_none()
                {
                    g.sim.aim(px, py);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.inside = false;
                g.view.hovered = None;
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } if self.inside => {
                let [x, y] = self.cursor;
                if let Some(key) = button(x, y, g.view.draft.is_some()) {
                    g.action(key, d, el);
                    d.window.request_redraw();
                } else if !on_console(x, y) {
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
fn main() {
    let mut app = App {
        pacing: std::env::args()
            .any(|a| a == "--fps")
            .then(bench::Pacing::default),
        benchmark: std::env::args()
            .any(|a| a == "--bench")
            .then(|| bench::Trial::new(None)),
        ..Default::default()
    };
    EventLoop::new().unwrap().run_app(&mut app).unwrap();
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
        (520., Key::F11),
    ] {
        assert_eq!(button(x, 586., false), Some(key));
        assert!(on_console(x, 586.));
        assert_eq!(button(x, 650., false), None);
    }
    assert_eq!(button(852., 130., true), Some(Key::ArrowLeft));
    assert_eq!(button(1070., 130., true), Some(Key::ArrowRight));
    assert_eq!(button(1070., 130., false), None);
    assert_eq!(button(256., 586., false), None);
}
