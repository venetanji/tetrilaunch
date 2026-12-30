use super::*;
use art::Hit;
use campaign::{Career, Menu};
use gilrs::{Axis, Button, EventType, Gilrs};
use haptics::Pulse;
use winit::event::{MouseScrollDelta, TouchPhase};

const BUTTONS: [Button; 16] = [
    Button::South,
    Button::East,
    Button::West,
    Button::North,
    Button::LeftTrigger,
    Button::RightTrigger,
    Button::LeftTrigger2,
    Button::RightTrigger2,
    Button::Select,
    Button::Start,
    Button::LeftThumb,
    Button::RightThumb,
    Button::DPadUp,
    Button::DPadDown,
    Button::DPadLeft,
    Button::DPadRight,
];

fn pad_family(vendor: Option<u16>, name: &str) -> campaign::PadStyle {
    let name = name.to_ascii_lowercase();
    if vendor == Some(0x054c)
        || [
            "dualsense",
            "dualshock",
            "dual shock",
            "playstation",
            "ps4 controller",
            "ps5 controller",
        ]
        .iter()
        .any(|part| name.contains(part))
    {
        campaign::PadStyle::PlayStation
    } else {
        campaign::PadStyle::Standard
    }
}

fn controller_style(pads: &Gilrs, active: Option<gilrs::GamepadId>) -> Option<campaign::PadStyle> {
    let device = active
        .and_then(|id| pads.connected_gamepad(id))
        .or_else(|| pads.gamepads().next().map(|(_, p)| p))?;
    Some(pad_family(device.vendor_id(), device.name()))
}

fn swap_binding<T: PartialEq>(list: &mut [T], index: usize, value: T) {
    if let Some(other) = list.iter().position(|v| *v == value) {
        list.swap(index, other)
    } else {
        list[index] = value
    }
}
fn dpad(i: usize) -> Key {
    [
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
    ][i - 12]
}
fn stick_rate(v: f32) -> f32 {
    v.signum() * ((v.abs() - 0.22) / 0.78).clamp(0., 1.)
}
// Per fixed physics step. A small deflection fine-tunes a gap, a full
// deflection crosses an eleven-cell rack in a second. Up is positive on pads.
fn target_delta([x, y]: [f32; 2]) -> Option<[f32; 2]> {
    let length = x.hypot(y);
    let rate = stick_rate(length);
    if rate == 0. {
        return None;
    }
    let gain = 440. * STEP as f32 * rate * (0.22 + 0.78 * rate) / length;
    Some([x * gain, -y * gain])
}
fn stick_pull(smooth: &mut [f32; 2], stick: [f32; 2], assist: bool) -> Option<[f32; 2]> {
    if stick[0].hypot(stick[1]) <= 0.22 {
        *smooth = [0.; 2];
        return None;
    }
    // gamepad.ts applies a 0.3 lerp at 60 Hz. Two native ticks span a frame.
    let k = if assist { 1. - 0.7f32.sqrt() } else { 1. };
    for (s, target) in smooth.iter_mut().zip(stick) {
        *s += (target - *s) * k;
    }
    let len = smooth[0].hypot(smooth[1]);
    if len == 0. {
        return None;
    }
    // Preserve the original gamepad response independently of touch travel.
    let ratio = (len * 240. - 28.) / 192.;
    let distance = sim::Sim::drag_for_power(ratio) / len;
    Some([smooth[0] * distance, -smooth[1] * distance])
}
fn navigate(c: &mut Career, k: Key) {
    if matches!(k, Key::Space | Key::Enter | Key::NumpadEnter) && c.dismiss_unlock() {
        c.feedback = Some(Pulse::Tap);
        return;
    }
    let Some(menu) = &c.menu else { return };
    let len = menu.items.len();
    let page = art::PAGE;
    if let campaign::Layout::Workshop(s) = &menu.layout {
        let next = match k {
            Key::Escape if c.focus >= s.plates.len() && c.focus < len - 1 => Some(s.selected),
            Key::Tab => Some((c.focus + 1) % len),
            Key::Home => Some(0),
            Key::End => Some(len - 1),
            Key::PageUp | Key::PageDown => return,
            _ => None,
        };
        if let Some(index) = next {
            progression::workshop_focus(c, index);
            return;
        }
    }
    if !matches!(menu.layout, campaign::Layout::List) {
        let dir = match k {
            Key::ArrowLeft | Key::KeyA => Some((-1., 0.)),
            Key::ArrowRight | Key::KeyD => Some((1., 0.)),
            Key::ArrowDown | Key::KeyS => Some((0., 1.)),
            Key::ArrowUp | Key::KeyW => Some((0., -1.)),
            _ => None,
        };
        if let Some((dx, dy)) = dir {
            let next = menu.neighbour(c.focus, dx, dy);
            progression::workshop_focus(c, next);
            return;
        }
    }
    match k {
        Key::Escape => {
            let id = menu.back.clone();
            c.activate(&id);
        }
        Key::Space | Key::Enter | Key::NumpadEnter => {
            if let Some(i) = menu.items.get(c.focus).filter(|i| !i.disabled) {
                let id = i.action.clone();
                c.activate(&id);
            }
        }
        _ if len == 0 => (),
        Key::ArrowRight | Key::KeyD if menu.is_draft() => c.focus = 1,
        Key::ArrowLeft | Key::KeyA if menu.is_draft() => c.focus = 0,
        Key::ArrowDown | Key::KeyS if menu.is_draft() => c.focus = 2,
        Key::ArrowUp | Key::KeyW if menu.is_draft() => {
            c.focus = menu.items.iter().position(|ch| ch.selected).unwrap_or(0)
        }
        Key::ArrowDown | Key::KeyS | Key::Tab => c.focus = (c.focus + 1) % len,
        Key::ArrowUp | Key::KeyW => c.focus = (c.focus + len - 1) % len,
        Key::PageDown | Key::ArrowRight | Key::KeyD => c.focus = (c.focus + page).min(len - 1),
        Key::PageUp | Key::ArrowLeft | Key::KeyA => c.focus = c.focus.saturating_sub(page),
        Key::Home => c.focus = 0,
        Key::End => c.focus = len - 1,
        _ => (),
    }
}

fn tick(c: &mut Career, sim: &mut sim::Sim, events: &mut Vec<Event>) {
    let bonus = sim.bonus_play();
    let relief = sim.report().incinerated;
    let batch = sim.step();
    let lines = batch
        .iter()
        .filter(|e| matches!(e, Event::Clear { .. }))
        .count();
    if lines > 0
        && !bonus
        && (c.bay.as_ref().is_some_and(|b| b.mode == "contract")
            || c.run.as_ref().is_some_and(|r| !r.sandbox))
    {
        if lines >= 3 {
            c.award("TRIPLE_CLEAR");
        }
        if lines >= 4 {
            c.award("QUAD_CLEAR");
        }
        if sim.scrap_count() == 0 {
            c.award("ALL_CLEAR");
        }
    }
    events.extend(batch);
    let report = sim.report();
    if report.incinerated > relief {
        c.feedback = Some(Pulse::Success);
    }
    if let Some(run) = &mut c.run {
        run.congested |= report.congested;
    }
    if sim.finished() {
        c.feedback = Some(if report.won {
            Pulse::Success
        } else {
            Pulse::Impact
        });
        c.finish(report);
    }
}

pub struct Native {
    #[cfg(feature = "steam")]
    steam: Option<steam::Session>,
    c: Career,
    storage: save::Storage,
    error: Option<Menu>,
    sim: Option<sim::Sim>,
    before_shots: Vec<sim::Sim>,
    view: View,
    audio: audio::Audio,
    events: Vec<Event>,
    clear_until: f32,
    held: HashSet<Key>,
    rumble: haptics::Pad,
    pad: Option<Gilrs>,
    buttons: [bool; 16],
    stick: [f32; 2],
    smooth: [f32; 2],
    nav_axis: [bool; 2],
    repeat: Option<(usize, Instant)>,
    cursor: Option<[f32; 2]>,
    launch_at: Option<[f32; 2]>,
    click: bool,
    drag: Option<(u64, [f32; 2])>,
    lob: Option<(f32, f32)>,
    loft: f32,
    scroll: f32,
    last: Instant,
    carry: f64,
    playhead: tempo::Playhead,
    focused: bool,
    suspended: bool,
}
impl Native {
    pub fn new(_el: &ActiveEventLoop) -> std::io::Result<Self> {
        let practice = std::env::args().any(|s| s == "--practice");
        let song_run = std::env::args().any(|s| s == "--song-run");
        #[cfg(any(feature = "steam", not(target_os = "android")))]
        let disposable = std::env::args().any(|s| disposable_flag(&s));
        #[cfg(feature = "steam")]
        let (steam, mut storage) = if disposable {
            (None, save::Storage::open(true)?)
        } else {
            let (client, storage) = steam::Session::open()?;
            (Some(client), storage)
        };
        #[cfg(all(target_os = "android", not(feature = "steam")))]
        let mut storage = {
            use winit::platform::android::ActiveEventLoopExtAndroid;
            let dir = _el
                .android_app()
                .internal_data_path()
                .ok_or_else(|| std::io::Error::other("No Activity files directory"))?;
            save::Storage::load(Some(dir.join("tetrilaunch-native")))?
        };
        #[cfg(not(any(feature = "steam", target_os = "android")))]
        let mut storage = save::Storage::open(disposable)?;
        let mut c = storage.enter(shift_seed(), practice);
        // Persist the music-timed career on normal launches. The explicit
        // rehearsal flag still starts a clean, disposable elevator session.
        c.song_run = song_run || !std::env::args().any(|s| s == "--clock-run");
        if song_run {
            if practice {
                c.home();
            } else {
                c.action("skip");
                #[cfg(all(target_os = "ios", target_abi = "sim"))]
                if std::env::args().any(|s| s == "--test-idle-frames") {
                    c.action("run:deep");
                }
            }
        }
        let game = Self::with_devices(c, storage, audio::Audio::new(), Gilrs::new().ok());
        #[cfg(feature = "steam")]
        let game = {
            let mut game = Self { steam, ..game };
            game.refresh_pad();
            game
        };
        Ok(game)
    }
    fn with_devices(
        mut c: Career,
        storage: save::Storage,
        audio: audio::Audio,
        pad: Option<Gilrs>,
    ) -> Self {
        c.pad_style = pad.as_ref().and_then(|pads| controller_style(pads, None));
        Self {
            #[cfg(feature = "steam")]
            steam: None,
            c,
            storage,
            error: None,
            sim: None,
            before_shots: Vec::new(),
            clear_until: 0.,
            view: View {
                practice_track: 13,
                session: None,
                pointer: None,
                hovered: None,
                draft: None,
                beat: Beat::default(),
                time: 0.,
                paused: false,
                muted: false,
                fx: true,
            },
            audio,
            events: vec![],
            held: HashSet::new(),
            rumble: Default::default(),
            pad,
            buttons: [false; 16],
            stick: [0.; 2],
            smooth: [0.; 2],
            nav_axis: [false; 2],
            repeat: None,
            cursor: None,
            launch_at: None,
            click: false,
            drag: None,
            lob: None,
            loft: 1.,
            scroll: 0.,
            last: Instant::now(),
            carry: 0.,
            playhead: tempo::Playhead::default(),
            focused: true,
            suspended: false,
        }
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(super) fn background(&mut self, d: &mut Display) {
        self.stop_rumble();
        self.suspended = true;
        self.focused = false;
        self.release();
        if self.c.menu.is_none() {
            self.c.pause();
        }
        self.audio.update(true, false, &[]);
        self.sync(d);
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(super) fn foreground(&mut self) {
        self.suspended = false;
        self.focused = true;
        #[cfg(any(target_os = "android", target_os = "ios"))]
        self.c.refresh_store();
        self.last = Instant::now();
    }
    fn release(&mut self) {
        self.buttons.fill(false);
        self.held.clear();
        self.stick = [0.; 2];
        self.smooth = [0.; 2];
        self.repeat = None;
        self.nav_axis = [false; 2];
        self.drag = None;
        self.click = false;
        self.lob = None;
        self.scroll = 0.;
        self.view.hovered = None;
        // Pause clears held inputs, but the chosen point belongs to the bay.
        if self.c.bay.is_none() {
            self.view.pointer = None;
        }
    }
    fn load_bay(&mut self) {
        self.release();
        self.before_shots.clear();
        self.sim = self.c.bay.as_ref().map(sim::Sim::for_bay);
        self.playhead = tempo::Playhead::default();
        if self.c.bay.as_ref().is_some_and(|b| b.level.song_ticks > 0) {
            self.audio.start_take();
        }
        self.loft = 1.;
        // Hold the school preset across both phases of the physics clock
        // until the player moves the target or switches to manual aim.
        self.view.pointer = self.c.bay.as_ref().and_then(sim::Sim::opening_target);
    }
    fn apply_target(&mut self) {
        if let (Some(s), Some([x, y])) = (&mut self.sim, self.view.pointer) {
            s.aim_cursor(x, y, self.loft);
        }
    }
    fn sync(&mut self, d: &mut Display) {
        if self.error.is_some() {
            return;
        }
        #[cfg(feature = "steam")]
        let saving = self.c.dirty || self.c.switch.is_some();
        #[cfg(feature = "steam")]
        if saving && self.steam.as_ref().is_some_and(|sdk| !sdk.current()) {
            self.error = Some(
                Menu::new("Steam account changed")
                    .info("Restart the game from Steam to load this account."),
            );
            self.release();
            return;
        }
        if let Err(e) = self.storage.flush(&mut self.c) {
            let action = if MOBILE { "Tap" } else { "Press Enter" };
            self.error = Some(Menu::new("Save failed").info(format!("{e}. {action} to retry.")));
            self.release();
            return;
        }
        #[cfg(feature = "steam")]
        if let Some(sdk) = &mut self.steam {
            if saving && sdk.current() {
                sdk.saved(self.storage.saved_awards().chain(self.c.awards.iter()));
            }
        }
        if std::mem::take(&mut self.c.start_pending) {
            self.load_bay();
            self.events.clear();
            self.clear_until = 0.;
            d.art.reset();
            self.launch_at = self.cursor;
            self.carry = 0.;
            self.last = Instant::now();
        } else if self.c.bay.is_none() && self.sim.take().is_some() {
            self.before_shots.clear();
            self.release();
            self.events.clear();
            self.clear_until = 0.;
            d.art.reset();
        }
    }
    fn fullscreen(d: &Display) {
        d.window.set_fullscreen(if d.window.fullscreen().is_some() {
            None
        } else {
            Some(winit::window::Fullscreen::Borderless(None))
        });
    }
    fn system_rack(&self) -> art::SystemRack {
        match (&self.c.bay, &self.sim) {
            (Some(bay), Some(sim)) if bay.level.fit_room.is_none() => {
                art::SystemRack::new(bay.rig, sim.report().charges)
            }
            _ => art::SystemRack::default(),
        }
    }
    fn fitting(&self) -> bool {
        self.c
            .bay
            .as_ref()
            .is_some_and(|b| b.level.fit_room.is_some())
    }
    fn command(&mut self, i: usize) {
        if self.c.menu.is_some() || self.error.is_some() {
            return;
        }
        if i == 0 {
            self.apply_target();
            if self.fitting() {
                if let Some(s) = self.sim.as_ref().filter(|s| s.ready()) {
                    self.before_shots.push(s.clone());
                }
            }
        } else if i == 7 && self.fitting() {
            if let Some(before) = self.before_shots.pop() {
                self.sim = Some(before);
                self.release();
                self.carry = 0.;
                self.events.clear();
                self.events.push(Event::Sound(Cue::Pick));
                self.c.feedback = Some(Pulse::Tap);
            }
            return;
        }
        let Some(s) = self.sim.as_mut() else { return };
        if matches!(i, 1 | 2 | 7..=11) {
            self.c.feedback = Some(Pulse::Tap);
        }
        match i {
            0 => self.events.extend(s.fire()),
            1 => {
                for _ in 0..3 {
                    s.rotate()
                }
            }
            2 => s.rotate(),
            7 => self.events.extend(s.bond()),
            8 => self.events.extend(s.toggle_bomb()),
            9 => self.events.extend(s.thaw()),
            11 => {
                self.c.pause();
                self.release();
            }
            _ => (),
        }
    }
    // The verdict is recorded and saved immediately. Keep the board visible
    // for the final sweep, and let a press skip it without activating a
    // menu item the player hasn't seen yet.
    fn showing_clear(&self) -> bool {
        self.view.time < self.clear_until
            && self.error.is_none()
            && self.c.menu.is_some()
            && self.c.report.is_some_and(|r| r.won)
    }
    fn skip_clear(&mut self) -> bool {
        if !self.showing_clear() {
            return false;
        }
        self.clear_until = 0.;
        true
    }
    fn key(&mut self, d: &Display, k: Key) {
        if self.skip_clear() {
            return;
        }
        if self.error.is_some() {
            if k == Key::Enter {
                self.error = None
            }
            return;
        }
        if k == Key::F11 {
            Self::fullscreen(d);
            return;
        }
        if let Some((pad, i)) = self.c.capture {
            if !pad && k != Key::Escape {
                swap_binding(&mut self.c.settings.keys, i, format!("{k:?}"));
                self.c.save();
            } else if k != Key::Escape {
                return;
            }
            self.c.capture = None;
            self.c.bindings(pad);
            return;
        }
        let bind = self
            .c
            .settings
            .keys
            .iter()
            .position(|v| v == &format!("{k:?}"));
        if self.c.menu.is_some() {
            if bind == Some(11)
                && self.c.paused
                && self.c.menu.as_ref().is_some_and(|m| m.back == "resume")
            {
                self.c.resume();
            } else {
                navigate(&mut self.c, k);
            }
        } else if k == Key::Escape {
            self.command(11)
        } else if self.fitting() && matches!(k, Key::Backspace | Key::KeyZ) && bind.is_none() {
            self.command(7);
        } else if let Some(i) = bind {
            self.command(i);
        }
    }
    fn pad_axis(&mut self, axis: Axis, value: f32) {
        match axis {
            Axis::LeftStickX => self.stick[0] = value,
            Axis::LeftStickY => self.stick[1] = value,
            _ => (),
        }
    }
    fn play_button(&mut self, i: usize) {
        let Some(action) = self
            .c
            .settings
            .pads
            .iter()
            .position(|&v| usize::from(v) == i)
        else {
            return;
        };
        if !(3..=6).contains(&action) {
            self.command(action);
            return;
        }
        // Manual D-pad trim moves one increment per press.
        self.view.pointer = None;
        if let (Some(sim), Some(bay)) = (&mut self.sim, &self.c.bay) {
            let delta = 0.4 / (19. * bay.level.launch_power);
            match action {
                3 => sim.trim(-0.035, 0.),
                4 => sim.trim(0.035, 0.),
                5 => sim.trim(0., delta),
                _ => sim.trim(0., -delta),
            }
        }
    }
    fn use_keyboard_or_pointer(&mut self) {
        self.c.keyboard_hints = true;
        self.rumble.deselect();
    }

    fn refresh_pad(&mut self) {
        let style = self.pad.as_ref().and_then(|pads| {
            let family = controller_style(pads, self.rumble.active())?;
            #[cfg(feature = "steam")]
            if pads.gamepads().count() == 1
                && self.steam.as_ref().is_some_and(steam::Session::playstation)
            {
                return Some(campaign::PadStyle::PlayStation);
            }
            Some(family)
        });
        if self.c.pad_style != style {
            self.c.pad_style = style;
            if self
                .c
                .menu
                .as_ref()
                .is_some_and(|m| m.title == "Controller")
                && self.c.capture.is_none()
            {
                self.c.bindings(true);
            }
        }
    }

    fn use_pad(&mut self, id: gilrs::GamepadId) {
        if self.rumble.active() != Some(id) {
            self.rumble.select(id);
            self.refresh_pad();
        }
        self.c.keyboard_hints = false;
        self.view.hovered = None;
    }

    fn pads(&mut self, d: &Display) {
        while let Some(ev) = self.pad.as_mut().and_then(Gilrs::next_event) {
            if matches!(ev.event, EventType::Disconnected) {
                self.rumble.disconnect(ev.id);
            }
            if matches!(ev.event, EventType::Connected | EventType::Disconnected) {
                self.refresh_pad();
            }
            if !self.focused || self.overlay_active() {
                continue;
            }
            match ev.event {
                EventType::ButtonPressed(b, _) | EventType::ButtonReleased(b, _) => {
                    let Some(i) = BUTTONS.iter().position(|&v| v == b) else {
                        continue;
                    };
                    self.buttons[i] = matches!(ev.event, EventType::ButtonPressed(..));
                    if !self.buttons[i] {
                        if self.repeat.is_some_and(|(b, _)| b == i) {
                            self.repeat = None;
                        }
                        continue;
                    }
                    self.use_pad(ev.id);
                    if self.skip_clear() {
                        continue;
                    }
                    if self.error.is_some() {
                        if i == 0 {
                            self.error = None
                        }
                        continue;
                    }
                    if let Some((pad, j)) = self.c.capture {
                        if pad {
                            swap_binding(&mut self.c.settings.pads, j, i as u8);
                            self.c.capture = None;
                            self.c.save();
                            self.c.bindings(true);
                        } else if i == 1 {
                            self.key(d, Key::Escape);
                        }
                    } else if self.c.menu.is_some() {
                        if i >= 12 {
                            self.repeat =
                                Some((i, Instant::now() + std::time::Duration::from_millis(400)));
                        }
                        navigate(
                            &mut self.c,
                            match i {
                                0 | 9 => Key::Enter,
                                1 => Key::Escape,
                                12 => Key::ArrowUp,
                                13 => Key::ArrowDown,
                                14 | 4 => Key::ArrowLeft,
                                15 | 5 => Key::ArrowRight,
                                _ => continue,
                            },
                        );
                    } else {
                        self.play_button(i);
                    }
                }
                EventType::AxisChanged(axis, value, _) => {
                    if matches!(axis, Axis::LeftStickX | Axis::LeftStickY) && value.abs() > 0.35 {
                        self.use_pad(ev.id);
                    }
                    self.pad_axis(axis, value)
                }
                EventType::Disconnected => {
                    self.release();
                    if self.c.menu.is_none() {
                        self.c.pause();
                    }
                }
                _ => (),
            }
        }
        if self.error.is_some() || self.c.menu.is_none() || self.c.capture.is_some() {
            self.repeat = None;
            return;
        }
        if let Some((i, when)) = self.repeat {
            if Instant::now() >= when {
                navigate(&mut self.c, dpad(i));
                self.repeat = Some((i, Instant::now() + std::time::Duration::from_millis(120)));
            }
        }
        for (axis, value) in self.stick.iter().copied().enumerate() {
            if value.abs() < 0.35 {
                self.nav_axis[axis] = false;
            }
            if !self.nav_axis[axis] && value.abs() > 0.55 {
                self.nav_axis[axis] = true;
                navigate(
                    &mut self.c,
                    match (axis, value > 0.) {
                        (0, true) => Key::ArrowRight,
                        (0, false) => Key::ArrowLeft,
                        (_, true) => Key::ArrowUp,
                        (_, false) => Key::ArrowDown,
                    },
                );
            }
        }
    }
    fn movement(&mut self) {
        let settings = &self.c.settings;
        let down = |i: usize, k: Key| {
            f32::from(
                self.held.contains(&k)
                    || self
                        .held
                        .iter()
                        .any(|v| format!("{v:?}") == settings.keys[i]),
            )
        };
        let angle = down(4, Key::ArrowDown) - down(3, Key::ArrowUp);
        let power = down(5, Key::ArrowRight) - down(6, Key::ArrowLeft);
        let auto = self
            .held
            .iter()
            .any(|v| format!("{v:?}") == settings.keys[10])
            || self.buttons.get(settings.pads[10] as usize) == Some(&true);
        let sim = self.sim.as_mut().unwrap();
        sim.set_auto_held(auto);
        // Share the mouse target and its solver, including aim before fire.
        // Returning the left stick to neutral keeps the chosen point.
        if !settings.stick_sling && self.drag.is_none() && self.lob.is_none() {
            if let Some(delta) = target_delta(self.stick) {
                let target = sim.move_target(self.view.pointer, delta);
                self.view.pointer = Some(target);
                self.view.hovered = None;
                self.smooth = [0.; 2];
                sim.aim_cursor(target[0], target[1], self.loft);
                return;
            }
        }
        if settings.stick_sling {
            if let Some([dx, dy]) = stick_pull(&mut self.smooth, self.stick, settings.stick_assist)
            {
                self.view.pointer = None;
                sim.pull(dx, dy);
            }
        }
        if angle != 0. || power != 0. {
            self.view.pointer = None;
        }
        sim.trim(
            angle * 0.0175,
            power * 0.2 / (19. * self.c.bay.as_ref().unwrap().level.launch_power),
        );
    }
    fn point(&mut self, d: &Display, p: winit::dpi::PhysicalPosition<f64>) {
        let [x, y] = self.input_point(d, p);
        let old = self.cursor;
        self.cursor = ((0.0..1280.).contains(&x) && (0.0..720.).contains(&y)).then_some([x, y]);
        if self.error.is_some() || self.c.capture.is_some() || self.showing_clear() {
            return;
        }
        // Ignore the cursor placement sent on focus and tiny stick/mouse noise.
        if old.is_some_and(|[a, b]| (x - a).hypot(y - b) >= 2.)
            && self.cursor.is_some()
            && !self.c.keyboard_hints
        {
            self.use_keyboard_or_pointer();
        }
        if let Some(m) = &self.c.menu {
            if old.is_none() || old == self.cursor {
                return;
            }
            if let Some(Hit::Row(i)) = art::yard_hit(m, self.c.focus, x, y) {
                self.c.focus = i;
            }
        } else if let Some(s) = self.sim.as_mut() {
            if let Some((_, [ox, oy])) = self.drag {
                s.pull(x - ox, y - oy);
                return;
            }
            if let Some((start, l)) = self.lob {
                self.loft = (l + (start - y) / 150.).clamp(0., 1.);
                if let Some([a, b]) = self.view.pointer {
                    s.aim_cursor(a, b, self.loft);
                }
                return;
            }
            if self
                .launch_at
                .is_some_and(|[a, b]| (x - a).hypot(y - b) < 8.)
            {
                return;
            }
            self.launch_at = None;
            if self.cursor.is_some() && !on_console(x, y) {
                self.view.pointer = self.cursor;
                s.aim_cursor(x, y, self.loft);
            }
            self.view.hovered = self.system_rack().at(x, y);
        }
    }
    fn input_point(&self, d: &Display, p: winit::dpi::PhysicalPosition<f64>) -> [f32; 2] {
        let playing = self.c.menu.is_none() && self.error.is_none() && self.sim.is_some();
        let field = if playing {
            play_field(
                d.content(),
                d.config.height,
                MOBILE,
                self.c.settings.left_rail,
            )
        } else {
            art::menu_field(d.content(), self.error.as_ref().or(self.c.menu.as_ref()))
        };
        field_point(field, p.x as f32, p.y as f32)
    }
    // Don't feed touch events through mouse hover. A turn, including
    // its release after the aiming finger lifts, must never retarget.
    fn touch(&mut self, id: u64, phase: TouchPhase, [x, y]: [f32; 2]) {
        if phase == TouchPhase::Started {
            self.use_keyboard_or_pointer();
            if let Some(error) = &self.error {
                // Consume this press. The next sync retries the still-dirty
                // career before play can resume. Never dismiss account errors.
                if error.title == "Save failed" {
                    self.error = None;
                }
                return;
            }
            if self.skip_clear() {
                return;
            }
            if let Some((pad, _)) = self.c.capture.take() {
                self.c.bindings(pad);
                return;
            }
            if self.c.menu.is_none() {
                let control_x = if self.c.settings.left_rail && x < 0. {
                    x + 1280. + RAIL
                } else if x >= 1280. {
                    if self.c.settings.left_rail || x < 1280. + TRIM {
                        return;
                    }
                    x - TRIM
                } else {
                    x
                };
                if self.fitting() && (0.0..=570.).contains(&control_x) && y >= 390. {
                    if art::undo_at(control_x, y) {
                        self.command(7);
                    }
                    return;
                }
                if let Some(action) = art::touch_command(control_x, y)
                    .or_else(|| self.system_rack().command(control_x, y))
                {
                    self.command(action);
                    return;
                }
            }
            if self.drag.is_none() && (0.0..1280.).contains(&x) && (0.0..720.).contains(&y) {
                self.cursor = Some([x, y]);
                self.launch_at = None;
                self.press(Some(id));
            }
            return;
        }
        let Some((owner, [a, b])) = self.drag else {
            return;
        };
        if owner != id {
            return;
        }
        if phase != TouchPhase::Moved {
            self.drag = None;
        }
        if phase == TouchPhase::Cancelled {
            return;
        }
        // A drag starting on the puzzle grid shares the mouse and stick
        // target. Pulling from the cannon still uses the normal slingshot.
        if self.fitting() && a >= 960. {
            self.view.pointer = Some([x, y]);
            self.apply_target();
            if phase == TouchPhase::Ended {
                self.command(0);
            }
            return;
        }
        if let Some(s) = self.sim.as_mut() {
            let power = s.pull(x - a, y - b);
            // Only the press must be inside the field. The owning finger
            // can lift in a letterbox or safe margin. Use the full delta
            // for direction and let pull() cap its power.
            if phase == TouchPhase::Ended && power >= sim::Sim::MIN_FIRE_RATIO {
                self.command(0);
            }
        }
    }
    fn press(&mut self, touch: Option<u64>) {
        if self.skip_clear() {
            return;
        }
        let Some([x, y]) = self.cursor else { return };
        if self.c.capture.is_some() || self.error.is_some() {
            return;
        }
        if let Some(m) = &self.c.menu {
            match art::yard_hit(m, self.c.focus, x, y) {
                Some(Hit::Row(i)) => {
                    self.c.focus = i;
                    if m.items[i].action.starts_with("floor:") {
                        let action = m.items[i].action.clone();
                        self.c.activate(&action);
                    } else {
                        navigate(&mut self.c, Key::Enter);
                    }
                }
                Some(Hit::Back) => navigate(&mut self.c, Key::Escape),
                Some(Hit::Page(dir)) => navigate(
                    &mut self.c,
                    if dir > 0 { Key::PageDown } else { Key::PageUp },
                ),
                Some(Hit::Beacon) => self.c.activate("beacon"),
                None => (),
            }
            self.launch_at = self.cursor;
        } else if self.fitting() && art::undo_at(x, y) {
            self.command(7);
        } else if self.launch_at.is_none() && !on_console(x, y) {
            if let Some(id) = touch {
                self.view.pointer = (self.fitting() && x >= 960.).then_some([x, y]);
                self.apply_target();
                self.drag = Some((id, [x, y]));
            } else {
                self.click = true;
            }
        }
    }
    fn mouse_leave(&mut self) {
        // Leaving the window ends hover, not a held launch. Focus loss
        // and suspension still cancel the gesture through release().
        self.cursor = None;
        self.view.hovered = None;
        self.lob = None;
    }
    fn mouse_up(&mut self) {
        if std::mem::take(&mut self.click) {
            self.command(0);
        }
    }
    fn wheel(&mut self, delta: MouseScrollDelta) {
        if self.showing_clear() {
            return;
        }
        if self.c.capture.is_some() || self.error.is_some() {
            return;
        }
        self.scroll += match delta {
            MouseScrollDelta::LineDelta(_, v) => v.signum(),
            MouseScrollDelta::PixelDelta(v) => v.y as f32 / 100.,
        };
        if self.scroll.abs() < 1. {
            return;
        }
        self.use_keyboard_or_pointer();
        let up = self.scroll > 0.;
        self.scroll = self.scroll.fract();
        if self.c.menu.is_some() {
            navigate(&mut self.c, if up { Key::ArrowUp } else { Key::ArrowDown });
        } else if self.c.settings.wheel_rotates {
            self.command(if up { 1 } else { 2 });
        } else {
            self.loft = (self.loft + if up { 0.2 } else { -0.2 }).clamp(0., 1.);
            self.apply_target();
        }
    }
    fn overlay_active(&self) -> bool {
        #[cfg(feature = "steam")]
        return self.steam.as_ref().is_some_and(|s| s.overlay);
        #[cfg(not(feature = "steam"))]
        false
    }
    fn stop_rumble(&mut self) {
        self.rumble.stop();
        #[cfg(feature = "steam")]
        if let Some(sdk) = &mut self.steam {
            sdk.stop_rumble();
        }
    }
    fn take_feedback(&mut self) -> Option<Pulse> {
        let pulse = Pulse::collect(&mut self.c.feedback, &self.events);
        if !self.c.settings.haptics
            || !self.focused
            || self.suspended
            || self.overlay_active()
            || self.error.is_some()
        {
            self.stop_rumble();
            return None;
        }
        pulse
    }
    fn frame(&mut self, d: &mut Display, frame: wgpu::SurfaceTexture, _el: &ActiveEventLoop) {
        #[cfg(feature = "steam")]
        if let Some(sdk) = &mut self.steam {
            let previous = sdk.overlay;
            sdk.update(
                self.c
                    .bay
                    .as_ref()
                    .map_or("In the yard", |b| b.level.name.as_str()),
            );
            if !sdk.current() && self.error.is_none() {
                self.error = Some(
                    Menu::new("Steam account changed")
                        .info("Restart the game from Steam to load this account."),
                );
                self.release();
            } else if previous != sdk.overlay {
                if sdk.overlay && self.c.menu.is_none() {
                    self.c.pause();
                }
                self.release();
            }
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        self.c.poll_store(_el);
        // Refresh an idle board at the UTC boundary. The day on a launched
        // ticket or Skydeck run stays pinned until the player leaves it.
        if self.c.bay.is_none() && self.error.is_none() && self.c.menu.is_some() {
            let day = campaign::today();
            if day != self.c.day {
                self.c.day = day;
                match self.c.menu.as_ref().unwrap().title.as_str() {
                    "Tier hub" => {
                        if let Some(campaign::Layout::Tower(h)) =
                            self.c.menu.as_ref().map(|m| &m.layout)
                        {
                            self.c.hub(h.floor)
                        }
                    }
                    "Skydeck" if self.c.menu.as_ref().unwrap().back == "home" => {
                        self.c.action("mission:skydeck")
                    }
                    "Local records" => self.c.action("records"),
                    _ => (),
                }
            }
        }
        let serial = self.c.serial;
        self.pads(d);
        if serial != self.c.serial {
            self.release();
        }
        self.sync(d);
        let was_playing = self.c.menu.is_none();
        let now = Instant::now();
        let elapsed = (now - self.last).as_secs_f64().min(0.1);
        self.last = now;
        if self.focused && self.error.is_none() && self.c.menu.is_none() && self.sim.is_some() {
            self.carry += if let Some(b) = self.c.bay.as_ref().filter(|b| b.level.song_ticks > 0) {
                self.playhead.advance(
                    elapsed,
                    self.audio.song_position(b.track),
                    f64::from(b.level.song_ticks) / 120.,
                )
            } else {
                elapsed
            };
            while self.carry >= STEP {
                self.movement();
                tick(&mut self.c, self.sim.as_mut().unwrap(), &mut self.events);
                self.carry -= STEP;
                if self.c.menu.is_some() {
                    self.release();
                    break;
                }
            }
            self.sync(d);
        }
        if self.c.menu.is_none() {
            self.apply_target();
        }
        let mut scene = self.sim.as_ref().map_or_else(Scene::default, |s| {
            s.desktop_scene((self.carry / STEP) as f32, self.view.pointer, self.loft)
        });
        if MOBILE && self.view.pointer.is_none() && self.c.menu.is_none() {
            scene.clip_to_stack();
        }
        scene.hud = self.c.bay.as_ref().map(|_| self.c.hud());
        if self.c.profile.has("survey") {
            scene.survey = self.sim.as_ref().map(sim::Sim::wind_average);
        }
        scene.menu = self.error.clone().or_else(|| self.c.menu.clone());
        if let Some(m) = &mut scene.menu {
            m.pad = self.c.prompt_style();
        }
        scene.focus = self.c.focus;
        const SWEEP: f32 = 1.05;
        if self.c.settings.fx
            && ((was_playing && scene.song_run && scene.won)
                || self.events.iter().any(|e| matches!(e, Event::Clear { .. })))
        {
            self.clear_until = self.view.time + SWEEP;
        }
        let end_sweep = self.showing_clear();
        let overlay = self.overlay_active();
        if let Some(pulse) = self.take_feedback() {
            #[cfg(any(target_os = "ios", target_os = "android"))]
            haptics::phone(pulse, _el);
            if let Some(pads) = self.pad.as_mut() {
                self.rumble.play(
                    pulse,
                    pads,
                    #[cfg(feature = "steam")]
                    self.steam.as_mut(),
                );
            }
        }
        let v = &mut self.view;
        v.practice_track = self.c.bay.as_ref().map_or(13, |b| b.track.min(13));
        v.paused = self.c.paused || self.error.is_some() || !self.focused || overlay;
        v.fx = self.c.settings.fx;
        if !v.paused {
            v.time += elapsed as f32;
        }
        self.audio
            .settings(self.c.settings.music, self.c.settings.sound);
        self.audio.route(&scene, v);
        v.beat = self.audio.update(v.paused, false, &self.events);
        if end_sweep {
            // Keep the end marker even when hiding the verdict for a line clear.
            scene.finish_age = Some((v.time + SWEEP - self.clear_until).max(0.));
            scene.menu = None;
            scene.over = false;
            scene.guide.clear();
            scene.target_cells.clear();
        }
        d.draw(frame, &scene, v, &self.events);
        #[cfg(all(target_os = "ios", target_abi = "sim"))]
        {
            static FIRST: std::sync::Once = std::sync::Once::new();
            FIRST.call_once(|| {
                eprintln!(
                    "First simulator draw: paused={}, menu={}, song={}, focused={}",
                    v.paused,
                    scene.menu.is_some(),
                    scene.song_run,
                    self.focused
                );
            });
        }
        #[cfg(all(target_os = "ios", target_abi = "sim"))]
        if scene.song_run && !v.paused && scene.menu.is_none() {
            // simctl launches a fresh, disposable Bay 1 without any input.
            // Count actual presents and check that the gameplay clock moved.
            use std::sync::atomic::{AtomicU32, Ordering};
            static START: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
            static FRAMES: AtomicU32 = AtomicU32::new(0);
            static CONFIRMED: std::sync::Once = std::sync::Once::new();
            let first = *START.get_or_init(|| scene.seconds);
            let frames = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
            if frames >= 30 && first.saturating_sub(scene.seconds) >= 4 {
                CONFIRMED.call_once(|| {
                    eprintln!(
                        "Tetrilaunch advanced without input: {frames} frames, timer {first} to {}, safe area {:?}",
                        scene.seconds, d.content()
                    )
                });
            }
        }
        self.events.clear();
    }
    #[cfg(target_os = "ios")]
    pub(super) fn active_surface(&self) -> bool {
        self.focused && !self.suspended
    }
    pub(super) fn present(
        &mut self,
        d: &mut Display,
        el: &ActiveEventLoop,
        pacing: &mut Option<bench::Pacing>,
    ) {
        match d.surface.get_current_texture() {
            Ok(frame) => {
                self.frame(d, frame, el);
                if let Some(stats) = pacing {
                    if self.view.paused {
                        stats.reset();
                    } else {
                        stats.presented(d);
                    }
                }
            }
            Err(wgpu::SurfaceError::OutOfMemory) => el.exit(),
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                d.surface.configure(&d.device, &d.config)
            }
            Err(e) => eprintln!("Skipped frame {e}"),
        }

        if self.c.quit {
            el.exit();
        }
    }
    pub fn event(
        &mut self,
        d: &mut Display,
        el: &ActiveEventLoop,
        event: WindowEvent,
        pacing: &mut Option<bench::Pacing>,
    ) {
        let serial = self.c.serial;
        match event {
            WindowEvent::CloseRequested => {
                if self.error.is_none() {
                    self.sync(d);
                    if self.error.is_none() {
                        el.exit();
                    }
                } else {
                    el.exit();
                }
                return;
            }
            WindowEvent::Focused(f) => {
                self.focused = f;
                #[cfg(any(target_os = "android", target_os = "ios"))]
                if f {
                    self.c.refresh_store();
                }
                if !f {
                    self.stop_rumble();
                    self.release();
                    if d.pause_on_window_loss() && self.c.menu.is_none() {
                        self.c.pause();
                    }
                }
            }
            WindowEvent::Resized(size) => {
                self.cursor = None;
                self.release();
                self.suspended = size.width == 0 || size.height == 0;
                if self.suspended {
                    if d.pause_on_window_loss() && self.c.menu.is_none() {
                        self.c.pause();
                    }
                    self.audio.update(true, false, &[]);
                } else {
                    if (size.width, size.height) != (d.config.width, d.config.height) {
                        println!("Render surface {}x{} px", size.width, size.height);
                    }
                    d.config.width = size.width;
                    d.config.height = size.height;
                    d.surface.configure(&d.device, &d.config);
                }
            }
            _ if self.overlay_active() && !matches!(event, WindowEvent::RedrawRequested) => return,
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    if actionable_key(&mut self.held, k, event.state, event.repeat, is_synthetic) {
                        self.use_keyboard_or_pointer();
                        self.key(d, k);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => self.point(d, position),
            WindowEvent::CursorLeft { .. } => self.mouse_leave(),
            WindowEvent::MouseWheel { delta, .. } => self.wheel(delta),
            WindowEvent::MouseInput { state, button, .. } => {
                if state.is_pressed() {
                    self.use_keyboard_or_pointer();
                }
                match (button, state.is_pressed()) {
                    (MouseButton::Left, true) => self.press(None),
                    (MouseButton::Left, false) => self.mouse_up(),
                    (MouseButton::Right, true) if self.c.settings.wheel_rotates => {
                        self.lob = self.cursor.map(|p| (p[1], self.loft))
                    }
                    (MouseButton::Right, false) => self.lob = None,
                    (MouseButton::Right, true) => self.command(2),
                    (MouseButton::Middle, true) => self.command(1),
                    _ => (),
                }
            }
            WindowEvent::Touch(t) => self.touch(t.id, t.phase, self.input_point(d, t.location)),
            WindowEvent::RedrawRequested if !self.suspended => {
                if !cfg!(target_os = "ios") {
                    self.present(d, el, pacing);
                    if self.focused {
                        d.window.request_redraw();
                    }
                }
                return;
            }
            _ => return,
        }
        if serial != self.c.serial {
            self.release();
        }
        self.sync(d);
        if self.c.quit {
            el.exit();
        }
        d.window.request_redraw();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn workshop_inspect_cancel_purchase_and_shortfall_use_separate_targets() {
        let mut c = Career::default();
        c.profile.licence = 10;
        c.profile.salvage = 85;
        c.tier = 1;
        c.action("run:workshop");
        let before = c.profile.clone();
        select(&mut c, "run:inspect:12");
        let action = |c: &Career| c.menu.as_ref().unwrap().items[c.focus].action.clone();
        assert_eq!(action(&c), "run:extra:1");
        navigate(&mut c, Key::Escape);
        assert_eq!(action(&c), "run:inspect:12");
        navigate(&mut c, Key::ArrowLeft);
        assert_eq!(action(&c), "run:inspect:11");
        navigate(&mut c, Key::ArrowRight);
        navigate(&mut c, Key::Enter);
        assert_eq!(before, c.profile);
        assert_eq!(c.feedback.take(), Some(Pulse::Tap));
        navigate(&mut c, Key::Enter);
        assert_eq!(c.feedback.take(), Some(Pulse::Success));
        assert_eq!(c.profile.salvage, 0);
        assert!(c.profile.has("scrap-cache"));
        select(&mut c, "run:inspect:11");
        assert_eq!(action(&c), "run:short:11");
        navigate(&mut c, Key::Enter);
        assert_eq!(c.menu.as_ref().unwrap().title, "Salvage needed");
        navigate(&mut c, Key::Escape);
        assert_eq!(action(&c), "run:inspect:11");
        assert!(!c.profile.has("survey"));
        select(&mut c, "run:system:8");
        assert!(!c
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .any(|ch| ch.action.starts_with("run:short:")));
    }

    #[test]
    fn workshop_buttons_fit_even_with_full_rack_or_every_system_stowed() {
        let mut c = Career::default();
        c.profile.licence = 10;
        c.profile.mark = 9;
        c.profile.salvage = 120;
        for slots in 4..=10 {
            c.profile.slots = slots;
            for owned in 1..=10 {
                for mounted in 0..=owned.min(slots) {
                    c.profile.loadout =
                        std::array::from_fn(|i| u8::from((i + 6) % 10 < owned as usize));
                    c.profile.stowed = std::array::from_fn(|i| {
                        c.profile.loadout[i] > 0 && (i + 6) % 10 >= mounted as usize
                    });
                    assert!(c.profile.valid());
                    c.action("run:workshop");
                    let menu = c.menu.as_ref().unwrap();
                    let campaign::Layout::Workshop(shop) = &menu.layout else {
                        panic!()
                    };
                    assert_eq!(shop.plates.len(), 12 + usize::from(slots < 10));
                    for (i, ch) in menu.items.iter().enumerate() {
                        let [x, y, w, h] = ch.bounds.unwrap();
                        for dx in [-w / 2., w / 2.] {
                            for dy in [-h / 2., h / 2.] {
                                assert!(
                                    (0.0..1280.).contains(&(x + dx))
                                        && (0.0..720.).contains(&(y + dy))
                                );
                                assert!(
                                    matches!(art::yard_hit(menu,i,x+dx,y+dy),Some(Hit::Row(j)) if j==i)
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    use super::*;

    fn select(c: &mut Career, action: &str) {
        c.focus = c
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .position(|i| !i.disabled && i.action == action)
            .unwrap_or_else(|| panic!("Missing {action} on {:?}", c.menu));
        navigate(c, Key::Enter);
    }
    #[test]
    fn pilot_can_ride_the_lift_and_launch_a_contract_by_direction() {
        use Key::{ArrowDown as Down, ArrowLeft as Left, ArrowUp as Up, Enter};
        let mut storage = save::Storage::open(true).unwrap();
        let mut c = storage.enter(140, false);
        let focused = |c: &campaign::Career| c.menu.as_ref().unwrap().items[c.focus].action.clone();
        assert_eq!(focused(&c), "play");
        for k in [Enter, Down, Enter] {
            navigate(&mut c, k);
        }
        assert_eq!(focused(&c), "run:deep");
        navigate(&mut c, Left);
        assert_eq!(focused(&c), "floor:1");
        for k in [Up, Enter] {
            navigate(&mut c, k);
        }
        assert_eq!(focused(&c), "floor:2");
        assert_eq!(c.tier, 1);
        assert!(
            matches!(&c.menu.as_ref().unwrap().layout, campaign::Layout::Tower(h) if h.floor == 1 && h.denied.is_some())
        );
        for k in [Down, Down, Enter] {
            navigate(&mut c, k);
        }
        assert_eq!(focused(&c), "mission:school");
        for k in [Left, Up, Enter, Down] {
            navigate(&mut c, k);
        }
        assert_eq!(focused(&c), "mission:contracts");
        navigate(&mut c, Enter);
        assert!(focused(&c).starts_with("mission:ticket:"));
        navigate(&mut c, Enter);
        assert_eq!(c.bay.as_ref().unwrap().mode, "contract");
    }

    #[test]
    fn draft_navigation_previews_a_choice_and_launches_the_shown_build() {
        let mut storage = save::Storage::open(true).unwrap();
        let mut c = storage.enter(140, false);
        c.action("skip");
        let rig = [1, 2, 3, 1, 3, 2, 2, 3, 1, 3];
        crate::progression::play_run(&mut c, crate::progression::Run::new(140, 1, rig, 90));
        crate::progression::finish(
            &mut c,
            campaign::Report {
                won: true,
                funds: 1200,
                ..Default::default()
            },
        );
        select(&mut c, "run:continue");
        assert!(c.menu.as_ref().unwrap().is_draft());
        navigate(&mut c, Key::ArrowDown);
        navigate(&mut c, Key::Enter);
        assert!(c.menu.as_ref().unwrap().items[2].disabled);
        navigate(&mut c, Key::ArrowRight);
        navigate(&mut c, Key::Enter);
        assert!(c.menu.as_ref().unwrap().items[1].selected);
        navigate(&mut c, Key::ArrowDown);
        navigate(&mut c, Key::Enter);
        assert!(c.menu.is_none());
        assert_eq!(c.hud().rig, rig);
        assert_eq!(c.hud().hazards.iter().sum::<u8>(), 1);
    }

    #[test]
    fn hud_uses_loaned_drill_and_school_levels() {
        let mut storage = save::Storage::open(true).unwrap();
        let mut c = storage.enter(140, false);
        select(&mut c, "mission:guide");
        select(&mut c, "mission:school");
        select(&mut c, "mission:flight:0");
        assert_eq!(c.hud().rig, [0; 10]);
        c.home();
        c.drill("magazine");
        assert_eq!(c.hud().rig, [0, 0, 0, 3, 0, 0, 0, 0, 0, 0]);
    }
    #[test]
    fn pad_dials_sling_deadzone_and_bindings() {
        assert_eq!(stick_rate(0.22), 0.);
        assert_eq!(stick_rate(-1.), -1.);
        assert!((stick_rate(0.61) - 0.5).abs() < 1e-5);
        let mut smooth = [0.; 2];
        assert!(stick_pull(&mut smooth, [0.1, 0.], true).is_none());
        stick_pull(&mut smooth, [-1., 0.], true);
        stick_pull(&mut smooth, [-1., 0.], true);
        assert!((smooth[0] + 0.3).abs() < 1e-5);
        assert_eq!(stick_pull(&mut smooth, [-1., 0.], false), Some([-110., 0.]));
        let mut pad = campaign::Settings::default().pads;
        swap_binding(&mut pad, 0, 2);
        assert_eq!((pad[0], pad[7]), (2, 0));
    }
    #[test]
    fn left_stick_moves_holds_and_fires_at_the_school_gap() {
        let mut storage = save::Storage::open(true).unwrap();
        let mut c = storage.enter(140, false);
        navigate(&mut c, Key::Enter);
        navigate(&mut c, Key::Enter);
        let mut game = Native::with_devices(c, storage, Default::default(), None);
        game.load_bay();
        for _ in 0..2 {
            game.sim.as_mut().unwrap().step();
            game.apply_target();
            let [x, y] = *game.sim.as_ref().unwrap().scene().guide.last().unwrap();
            assert!((x - 1120.).hypot(y - 700.) < 0.1);
        }
        assert!(target_delta([0.1, -0.1]).is_none());
        assert!(target_delta([0.35, 0.]).unwrap()[0] < 0.3);
        let [x, y] = target_delta([1., 1.]).unwrap();
        assert!((x.hypot(y) - 440. * STEP as f32).abs() < 0.001);

        game.pad_axis(Axis::RightStickY, 1.);
        game.movement();
        assert_eq!(game.view.pointer, Some([1120., 700.]));
        // No mouse event. One 120 Hz step at full deflection moves 3.67 px.
        game.pad_axis(Axis::LeftStickY, 1.);
        game.movement();
        assert!((game.view.pointer.unwrap()[1] - 696.3333).abs() < 0.1);
        game.pad_axis(Axis::LeftStickY, -1.);
        game.pad_axis(Axis::LeftStickX, 1.);
        for _ in 0..40 {
            game.movement();
        }
        assert_eq!(game.view.pointer, Some([1200., 700.]));
        game.pad_axis(Axis::LeftStickY, 0.);
        game.pad_axis(Axis::LeftStickX, -1.);
        for _ in 0..22 {
            game.movement();
        }
        let target = game.view.pointer.unwrap();
        assert!((target[0] - 1120.).abs() < 1.);
        game.pad_axis(Axis::LeftStickX, 0.);
        game.movement();
        assert_eq!(game.view.pointer, Some(target));
        assert!(game.cursor.is_none());
        game.command(0);
        for _ in 0..2400 {
            tick(&mut game.c, game.sim.as_mut().unwrap(), &mut game.events);
            if game.c.report.is_some() {
                break;
            }
        }
        assert!(game.c.report.unwrap().won);
    }

    #[test]
    fn touch_retries_a_failed_save_without_acting_on_the_underlying_menu() {
        let mut storage = save::Storage::open(true).unwrap();
        let c = storage.enter(140, false);
        let mut game = Native::with_devices(c, storage, Default::default(), None);
        game.c.save();
        game.error = Some(Menu::new("Save failed"));
        game.touch(1, TouchPhase::Started, [1004., 255.]);
        game.touch(1, TouchPhase::Ended, [1004., 255.]);
        assert!(game.error.is_none());
        assert_eq!(game.c.menu.as_ref().unwrap().title, "Tetrilaunch");
        assert!(game.c.dirty);
        game.storage.flush(&mut game.c).unwrap();
        assert!(!game.c.dirty);
    }

    #[test]
    fn touch_cancels_keyboard_and_gamepad_capture_without_rebinding() {
        let mut storage = save::Storage::open(true).unwrap();
        let c = storage.enter(140, false);
        let mut game = Native::with_devices(c, storage, Default::default(), None);
        let keys = game.c.settings.keys.clone();
        let pads = game.c.settings.pads;
        for pad in [false, true] {
            game.c.bindings(pad);
            game.c.action(if pad { "bind:p:0" } else { "bind:k:0" });
            assert!(game.c.capture.is_some());
            game.touch(1, TouchPhase::Started, [230., 613.]);
            assert!(game.c.capture.is_none());
            assert_eq!(game.c.settings.keys, keys);
            assert_eq!(game.c.settings.pads, pads);
        }
    }

    fn aiming_game() -> Native {
        let mut storage = save::Storage::open(true).unwrap();
        let mut c = storage.enter(140, false);
        navigate(&mut c, Key::Enter);
        navigate(&mut c, Key::Enter);
        let mut game = Native::with_devices(c, storage, Default::default(), None);
        game.load_bay();
        game
    }

    fn puzzle_game() -> Native {
        let mut game = aiming_game();
        for action in ["skip", "mission:contracts", "mission:ticket:0"] {
            game.c.action(action);
        }
        game.load_bay();
        assert!(game.fitting());
        game
    }

    #[test]
    fn puzzle_touch_can_correct_the_last_shot_without_disturbing_the_first() {
        let mut game = puzzle_game();
        let fire = |game: &mut Native, target: [f32; 2]| {
            game.touch(1, TouchPhase::Started, [1020., 520.]);
            game.touch(1, TouchPhase::Moved, target);
            game.touch(1, TouchPhase::Ended, target);
            for _ in 0..480 {
                game.sim.as_mut().unwrap().step();
            }
        };
        fire(&mut game, [1200., 675.]);
        let pile = game.sim.as_ref().unwrap().fit_cells();
        assert_eq!(pile.len(), 4);
        fire(&mut game, [990., 675.]);
        assert!(!game.sim.as_ref().unwrap().finished());
        game.touch(2, TouchPhase::Started, [457., 612.]);
        game.touch(2, TouchPhase::Ended, [457., 612.]);
        assert_eq!(game.sim.as_ref().unwrap().fit_cells(), pile);
        fire(&mut game, [1260., 660.]);
        assert!(game.sim.as_ref().unwrap().report().won);
    }

    #[test]
    fn puzzle_undo_restores_the_pile_and_ammo_after_a_miss() {
        let mut game = puzzle_game();
        let n = game.sim.as_ref().unwrap().scene().pieces_left;
        assert!(n >= 2);
        for _ in 0..n {
            game.view.pointer = Some([660., 610.]);
            game.command(0);
            game.command(0); // Reloading must not add an undo entry.
            for _ in 0..480 {
                game.sim.as_mut().unwrap().step();
            }
        }
        let sim = game.sim.as_ref().unwrap();
        assert_eq!(sim.scene().pieces_left, 0);
        assert!(!sim.report().won);
        assert!(!sim.ready());
        assert_eq!(game.before_shots.len(), n as usize);
        for expected in 1..=n {
            game.command(7);
            let sim = game.sim.as_ref().unwrap();
            assert_eq!(sim.scene().pieces_left, expected);
            assert!(sim.ready());
        }
        assert!(game.sim.as_ref().unwrap().fit_cells().is_empty());
        assert_eq!(game.sim.as_ref().unwrap().report().shots, 0);
        assert!(game.before_shots.is_empty());
    }

    #[test]
    fn muted_shot_and_ready_are_felt_once_each_even_when_aiming_for_seconds() {
        let mut game = aiming_game();
        game.c.settings.sound = false;
        game.c.settings.music = false;
        game.c.action("skip");
        game.c.action("run:deep");
        game.load_bay();
        game.c.feedback = None;
        assert_eq!(game.take_feedback(), None);
        game.command(0);
        assert_eq!(game.take_feedback(), Some(Pulse::Tap));
        let mut ticks = 0;
        for _ in 0..480 {
            let sim = game.sim.as_mut().unwrap();
            game.events = sim.step();
            let ready = sim.ready();
            if game.take_feedback() == Some(Pulse::Ready) {
                assert!(ready);
                ticks += 1;
            }
        }
        assert_eq!(ticks, 1);
        game.events.clear();
        game.c.activate("toggle:haptics");
        assert!(!game.c.settings.haptics);
        game.events.push(Event::Sound(Cue::ReloadReady));
        assert_eq!(game.take_feedback(), None);
        game.events.clear();
        game.c.activate("toggle:haptics");
        assert_eq!(game.take_feedback(), Some(Pulse::Tap));
        game.focused = false;
        game.c.feedback = Some(Pulse::Success);
        assert_eq!(game.take_feedback(), None);
        game.focused = true;
        assert_eq!(game.take_feedback(), None);
    }

    #[test]
    fn full_power_pull_fires_one_cell_from_the_wall_and_beyond_it() {
        // The last movement may be coalesced into the lift on a fast swipe.
        for (end, moved) in [(40., false), (-16., false), (-128., true)] {
            let mut game = aiming_game();
            game.touch(1, TouchPhase::Started, [150., 288.]);
            if moved {
                game.touch(1, TouchPhase::Moved, [113., 288.]);
                assert!(game.sim.as_ref().unwrap().scene().power < 0.3);
            }
            game.touch(1, TouchPhase::Ended, [end, 288.]);
            let shot = game.sim.as_ref().unwrap().scene();
            assert_eq!(shot.launches, 1, "release at x={end}");
            assert_eq!(shot.power, 1.);
            assert_eq!(shot.angle, 0.);
            assert!(game.drag.is_none());
        }
    }

    #[test]
    fn full_power_pull_can_still_be_retracted_or_cancelled() {
        let mut game = aiming_game();
        for (phase, end) in [(TouchPhase::Cancelled, -30.), (TouchPhase::Ended, 99.)] {
            game.touch(1, TouchPhase::Started, [150., 288.]);
            game.touch(1, TouchPhase::Moved, [-30., 288.]);
            assert_eq!(game.sim.as_ref().unwrap().scene().power, 1.);
            game.touch(1, phase, [end, 288.]);
            assert_eq!(game.sim.as_ref().unwrap().scene().launches, 0);
            assert!(game.drag.is_none());
        }
    }

    #[test]
    fn captured_mouse_release_survives_leaving_the_field_but_not_focus_loss() {
        let mut game = aiming_game();
        game.mouse_leave();
        game.press(None);
        game.mouse_up();
        assert_eq!(game.sim.as_ref().unwrap().scene().launches, 0);

        game.cursor = Some([700., 120.]);
        game.press(None);
        game.mouse_leave();
        game.release();
        game.mouse_up();
        assert_eq!(game.sim.as_ref().unwrap().scene().launches, 0);

        game.cursor = Some([700., 120.]);
        game.press(None);
        game.mouse_leave();
        game.mouse_up();
        assert!(!game.click);
        assert_eq!(game.sim.as_ref().unwrap().scene().launches, 1);
    }

    #[test]
    fn only_the_aiming_finger_can_launch_and_cancel_never_shoots() {
        let mut game = aiming_game();
        for phase in [TouchPhase::Cancelled, TouchPhase::Ended] {
            game.touch(1, TouchPhase::Started, [390., 175.]);
            game.touch(1, TouchPhase::Moved, [290., 235.]);
            game.touch(2, TouchPhase::Started, [1364., 356.]);
            game.touch(1, phase, [290., 235.]);
            game.touch(2, TouchPhase::Ended, [1364., 356.]);
            assert!(game.drag.is_none());
            assert!(game.view.pointer.is_none());
            assert_eq!(
                game.sim.as_ref().unwrap().scene().launches,
                u32::from(phase == TouchPhase::Ended)
            );
        }
    }

    #[test]
    fn second_finger_rotates_without_redirecting_or_firing_the_drag() {
        let mut game = aiming_game();
        game.cursor = Some([100., 110.]);
        let drag = Some((1, [200., 210.]));
        game.drag = drag;
        let before = game.sim.as_ref().unwrap().scene().rotation;
        for phase in [TouchPhase::Started, TouchPhase::Moved, TouchPhase::Ended] {
            game.touch(2, phase, [1364., 522.]);
        }
        assert_eq!(game.drag, drag);
        assert_eq!(game.cursor, Some([100., 110.]));
        assert_eq!(
            game.sim.as_ref().unwrap().scene().rotation,
            (before + 1) % 4
        );
        game.touch(3, TouchPhase::Started, [1364., 108.]);
        assert!(game.c.paused);
        assert_eq!(game.drag, None);
    }

    #[test]
    fn controller_rotation_clamps_the_outline_and_manual_trim_takes_over() {
        let mut storage = save::Storage::open(true).unwrap();
        let mut c = storage.enter(140, false);
        navigate(&mut c, Key::Enter);
        navigate(&mut c, Key::Enter);
        let mut game = Native::with_devices(c, storage, Default::default(), None);
        game.load_bay();
        game.pad_axis(Axis::LeftStickY, -1.);
        game.movement();
        game.command(2);
        game.pad_axis(Axis::LeftStickY, 1.);
        game.movement();
        assert!((game.view.pointer.unwrap()[1] - 636.3333).abs() < 0.1);
        game.pad_axis(Axis::LeftStickY, 0.);
        game.play_button(14);
        game.movement();
        assert!(game.view.pointer.is_none());
        assert!(game.sim.as_ref().unwrap().scene().guide.last().unwrap()[1] > 639.);
        game.pad_axis(Axis::LeftStickX, 1.);
        game.release();
        assert_eq!(game.stick, [0.; 2]);
    }

    #[test]
    fn a_loaned_demolition_charge_uses_its_visible_slot_only() {
        let mut storage = save::Storage::open(true).unwrap();
        let mut c = storage.enter(140, false);
        navigate(&mut c, Key::Enter);
        navigate(&mut c, Key::Enter);
        let bay = c.bay.as_mut().unwrap();
        bay.rig = [0; 10];
        bay.level.bomb_charges = 1;
        bay.level.bond_breaker_charges = 0;
        bay.level.thaw_charges = 0;
        let mut game = Native::with_devices(c, storage, Default::default(), None);
        game.load_bay();
        game.touch(1, TouchPhase::Started, [194., 627.]);
        assert_eq!(game.sim.as_ref().unwrap().scene().active, 0);
        game.touch(2, TouchPhase::Started, [300., 610.]);
        assert_eq!(game.sim.as_ref().unwrap().scene().active, 1);
        game.command(0);
        assert_eq!(game.sim.as_ref().unwrap().scene().bombs.len(), 1);
        assert_eq!(game.system_rack().at(300., 610.), None);
    }

    #[test]
    fn prompts_follow_input_without_forgetting_the_connected_controller() {
        use campaign::{Binding, PadStyle::*};
        assert_eq!(pad_family(Some(0x054c), "Wireless Controller"), PlayStation);
        assert_eq!(pad_family(None, "SONY DUALSENSE"), PlayStation);
        assert_eq!(pad_family(None, "Xbox 360 Controller"), Standard);
        let mut game = aiming_game();
        game.c.bay.as_mut().unwrap().rig[6] = 2;
        game.c.pause();
        assert!(game.c.menu.as_ref().unwrap().items[0]
            .detail
            .contains("Demolition Rack 2"));
        game.c.resume();
        game.c.pad_style = Some(PlayStation);
        assert_eq!(game.c.hud().bindings[0], Binding::Pad(PlayStation, 0));
        game.use_keyboard_or_pointer();
        assert_eq!(game.c.prompt_style(), None);
        assert_eq!(game.c.hud().bindings[0].name(), "Space");
        game.c.bindings(true);
        assert_eq!(
            game.c.menu.as_ref().unwrap().items[0].binding,
            Some(Binding::Pad(PlayStation, 0))
        );
        game.c.settings.keys.swap(1, 2);
        assert_eq!(game.c.hud().bindings[1].name(), "E");
        game.c.pad_style = Some(Standard);
        game.c.keyboard_hints = false;
        assert_eq!(game.c.hud().bindings[0], Binding::Pad(Standard, 0));
        game.c.pad_style = None;
        assert_eq!(game.c.hud().bindings[0].name(), "Space");
    }

    #[test]
    fn controller_system_labels_follow_the_buttons_that_arm_and_fire() {
        let mut storage = save::Storage::open(true).unwrap();
        let mut c = storage.enter(140, false);
        navigate(&mut c, Key::Enter);
        navigate(&mut c, Key::Enter);
        c.bay.as_mut().unwrap().level.bomb_charges = 1;
        let mut game = Native::with_devices(c, storage, Default::default(), None);
        game.c.pad_style = Some(campaign::PadStyle::PlayStation);
        game.load_bay();
        let index = |button| BUTTONS.iter().position(|b| *b == button).unwrap();
        assert_eq!(
            [9, 1, 2, 7, 8, 11].map(|i| game.c.hud().bindings[i].name().to_owned()),
            ["L2", "L1", "R1", "Square", "Triangle", "Options"]
        );
        game.play_button(index(Button::North));
        assert_eq!(game.sim.as_ref().unwrap().scene().active, 1);
        game.play_button(index(Button::North));
        swap_binding(&mut game.c.settings.pads, 8, index(Button::West) as u8);
        assert_eq!(game.c.hud().bindings[8].name(), "Square");
        game.play_button(index(Button::West));
        game.play_button(index(Button::South));
        let scene = game.sim.as_ref().unwrap().scene();
        assert_eq!(scene.bombs.len(), 1);
        assert_eq!(scene.charges[1], 0);
    }

    #[test]
    fn school_shot_through_to_the_next_lesson() {
        let mut storage = save::Storage::open(true).unwrap();
        let mut c = storage.enter(140, false);
        navigate(&mut c, Key::Enter);
        navigate(&mut c, Key::Enter);
        let mut sim = sim::Sim::for_bay(c.bay.as_ref().unwrap());
        sim.aim_cursor(1120., 700., 1.);
        sim.fire().unwrap();
        let mut events = vec![];
        for _ in 0..2400 {
            tick(&mut c, &mut sim, &mut events);
            if c.report.is_some() {
                break;
            }
        }
        assert!(c.report.unwrap().won);
        assert_eq!(c.profile.licence, 1);
        assert_eq!(c.menu.as_ref().unwrap().flight, Some(1));
        storage.flush(&mut c).unwrap();
        assert!(!c.awards.iter().any(|s| s == "ALL_CLEAR"));
    }
    #[test]
    #[ignore = "plays school through the Final Exam"]
    fn physical_flight_school() {
        let mut storage = save::Storage::open(true).unwrap();
        let mut c = storage.enter(140, false);
        select(&mut c, "mission:guide");
        select(&mut c, "mission:school");
        for i in 0..10 {
            select(&mut c, &format!("mission:flight:{i}"));
            if i < 7 {
                let mut sim = sim::Sim::for_bay(c.bay.as_ref().unwrap());
                let mut events = vec![];
                let phase = if i == 1 { 410 } else { 0 };
                for step in 0..4000 {
                    if step >= phase && (step - phase) % 536 == 0 && sim.ready() {
                        if i == 2 {
                            sim.rotate();
                        }
                        let x = if i == 3 && sim.scene().launches % 2 == 1 {
                            1000.
                        } else {
                            [1150., 1180., 1200., 1240., 1150., 1150., 1120.][i]
                        };
                        sim.aim_at(x, 675., 1.);
                        sim.fire().unwrap();
                    }
                    tick(&mut c, &mut sim, &mut events);
                    events.clear();
                    if sim.finished() {
                        break;
                    }
                }
            } else {
                fly(&mut c, [1, 0, 4][i - 7]);
            }
            assert_eq!(c.menu.as_ref().unwrap().flight, Some(i as u8 + 1));
            assert_eq!(c.profile.licence, i as u8 + 1, "flight {i} {:?}", c.report);
            storage.flush(&mut c).unwrap();
            if i == 3 {
                select(&mut c, "run:workshop");
                select(&mut c, "run:system:4");
                select(&mut c, "run:buy:4");
                select(&mut c, "mission:school");
            }
        }
        select(&mut c, "home");
        select(&mut c, "run:deep");
        assert_eq!(c.bay.unwrap().level.starting_funds, 280);
    }
    fn fly(c: &mut Career, policy: usize) {
        let bay = c.bay.as_ref().unwrap();
        let quota = bay.level.target_score;
        let mut sim = sim::Sim::for_bay(bay);
        let mut events = Vec::new();
        let mut next = policy % 8 * 13;
        let mut rng = rules::Random(policy as u32);
        let mut shot = 0;
        let mut first = None;
        for step in 0..120 * 250 {
            // Protect a lead, then resume shooting if a late spill erased it.
            if step >= next && sim.ready() && (!c.song_run || sim.report().funds < quota) {
                let scene = sim.scene();
                let mut counts = [0u32; 8];
                for block in &scene.blocks {
                    if (960.0..1280.0).contains(&block.x) && block.y >= 360. {
                        counts[((block.x - 960.) / 40.) as usize] += 1;
                    }
                }
                let col = (0..7usize)
                    .min_by_key(|&i| (counts[i] + counts[i + 1], i.abs_diff(3)))
                    .unwrap();
                let rotates = match policy % 5 {
                    0 => 0,
                    1 | 2 => usize::from(scene.next >= 5),
                    3 => usize::from([0, 3, 4].contains(&scene.next)),
                    _ => (rng.next() * 4.) as usize,
                };
                for _ in 0..rotates {
                    sim.rotate();
                }
                let x = if shot == 0 {
                    1040.
                } else {
                    (998. + col as f32 * 39. + (rng.next() as f32 - 0.5) * 48.).clamp(980., 1240.)
                };
                let y = 510. + (policy / 5 % 5) as f32 * 40.;
                sim.aim_at(x, y, 1.);
                sim.fire().unwrap();
                shot += 1;
                next = step + [0, 194, 218, 248, 274][policy / 25 % 5];
            }
            tick(c, &mut sim, &mut events);
            events.clear();
            if sim.bonus_play() && first.is_none() {
                first = Some(step + 1);
            }
            if sim.finished() {
                if c.song_run {
                    let run = c.run.as_ref().unwrap();
                    let l = &c.bay.as_ref().unwrap().level;
                    eprintln!(
                        "song {} tier {} quota {} first {:?} end {} expected {} won {}",
                        l.id,
                        run.mark,
                        l.target_score,
                        first,
                        step + 1,
                        l.song_ticks,
                        sim.report().won
                    );
                    if sim.report().won {
                        assert_eq!(step + 1, l.song_ticks as usize);
                        assert!(sim.report().funds >= l.target_score);
                        assert_eq!(sim.report().scrap, sim.report().lines * l.scrap_per_line);
                    }
                }
                return;
            }
        }
        panic!("No verdict")
    }
    #[test]
    #[ignore = "plays a full native Deep Run using visible pile heights"]
    fn physical_deep_run() {
        replay(false);
    }
    #[test]
    #[ignore = "plays all ten native tracks at the scaled quotas"]
    fn physical_song_run() {
        replay(true);
    }
    fn replay(song_run: bool) {
        let mut storage = save::Storage::open(true).unwrap();
        let mut c = storage.enter(140, false);
        c.song_run = song_run;
        select(&mut c, "play");
        select(&mut c, "skip");
        select(&mut c, "run:deep");
        for bay in 1..=10 {
            assert_eq!(c.run.unwrap().bay, bay);
            // Fixed replay, one attempt per bay. Entries select the first
            // launch time, rotations and target jitter for the pile reader.
            let policies = if song_run {
                // Allow time to place the opening loads and keep enough carry.
                [80, 4, 57, 16, 27, 4, 16, 1, 4, 8]
            } else {
                [20, 9, 9, 16, 12, 3, 1, 5, 4, 8]
            };
            fly(&mut c, policies[bay as usize - 1]);
            storage.flush(&mut c).unwrap();
            eprintln!("bay {bay} {:?}", c.report);
            assert!(c.report.unwrap().won);
            if bay == 10 {
                break;
            }
            select(&mut c, "run:continue");
            let can = |c: &Career, id: &str| {
                c.menu
                    .as_ref()
                    .unwrap()
                    .items
                    .iter()
                    .any(|i| i.action == id && !i.disabled)
            };
            if can(&c, "run:pay") {
                if can(&c, "run:add:4") {
                    select(&mut c, "run:add:4");
                }
                select(&mut c, "run:pay");
            }
            // Take Rebar Cargo on its introductory hand, then a numeric
            // alternative until accepting Rush Order at Final Inspection.
            let axis = [6, 2, 2, 1, 2, 2, 1, 1, 0][bay as usize - 1];
            select(&mut c, &format!("run:pick:{axis}"));
            select(&mut c, "run:launch");
        }
        assert_eq!(c.profile.sealed_marks, vec![1]);
        assert_eq!(c.records.len(), 1);
    }
}
