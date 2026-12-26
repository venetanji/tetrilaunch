// Use the same roles as run.ts BAY_TRACKS and main.ts syncMusic.
use super::{congestion::Congestion, Buses, Clip, Clock};
use crate::{
    model::{Scene, View},
    session::Phase,
};
use crossbeam_queue::ArrayQueue;
use std::sync::{mpsc, Arc, OnceLock};

macro_rules! track_list {
    ($(($id:literal, $name:literal)),+ $(,)?) => {
        pub(crate) const TRACK_NAMES: &[&str] = &[$($name),+];
        const TRACKS: &[&[u8]] = &[$(include_bytes!(concat!("../../../app/public/audio/music/", $id, ".mp3"))),+];
    };
}
track_list![
    ("bay-1", "FIRE INSIDE"),
    ("bay-2", "ECSTASY OF THE SENSES"),
    ("bay-3", "OASIS IN PARADISE"),
    ("bay-4", "LEVEL FOUR ON THE FLOOR"),
    ("bay-5", "LEVEL 5"),
    ("bay-6", "RAGGAE CIRCUIT"),
    ("bay-7", "CHIPDISCO"),
    ("bay-8", "NEON CIRCUIT"),
    ("bay-10", "NEON PIXEL PULSE"),
    ("bay-9", "NEON STATIC"),
    ("contract-1", "CHILL BEGINNING"),
    ("contract-2", "2 CHILL"),
    ("contract-3", "THREES"),
    ("menu", "PIXEL DREAMS"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sting {
    Clear,
    Refit,
    Lost,
    Complete,
    Broke,
    Time,
    Unlock,
}
impl Sting {
    fn bytes(self) -> &'static [u8] {
        macro_rules! file {
            ($name:literal) => {
                include_bytes!(concat!(
                    "../../../app/public/audio/stingers/",
                    $name,
                    ".mp3"
                ))
            };
        }
        match self {
            Self::Clear => file!("bayClear"),
            Self::Refit => file!("refit"),
            Self::Lost => file!("gameOver"),
            Self::Complete => file!("gameOver2"),
            Self::Broke => file!("brokeSettle"),
            Self::Time => file!("timeFinal"),
            Self::Unlock => file!("unlockFanfare"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Score {
    pub track: usize,
    pub take: u8,
    sting: Option<Sting>,
    pressure: u8,
}

impl Score {
    pub fn for_scene(s: &Scene, v: &View) -> Self {
        // A receipt already points at the next bay. Load its bed while the
        // current celebration is playing, without starting the next clock.
        let track = v
            .session
            .map_or(v.practice_track, |session| usize::from(session.run.bay - 1));
        let sting = if s.menu.as_ref().is_some_and(|m| m.unlock_fanfare()) {
            Some(Sting::Unlock)
        } else if s.over {
            Some(if !s.won {
                Sting::Lost
            } else if s.menu.as_ref().and_then(|m| m.flight) == Some(10)
                || s.hud.as_ref().is_some_and(|h| h.complete)
                || v.session
                    .is_some_and(|session| session.phase == Phase::Complete)
            {
                Sting::Complete
            } else if s.hud.as_ref().is_some_and(|h| h.refit)
                || v.session
                    .is_some_and(|session| session.receipt.is_some_and(|r| r.bay == 3))
            {
                Sting::Refit
            } else {
                Sting::Clear
            })
        } else if s.overtime {
            Some(Sting::Time)
        } else if s.broke && !s.song_run {
            Some(Sting::Broke)
        } else {
            None
        };
        let pressure = if s.over {
            0
        } else if s.severe {
            2
        } else {
            u8::from(s.overloaded)
        };
        Self {
            track,
            take: 0,
            sting,
            pressure,
        }
    }
}

struct Song {
    id: usize,
    audio: Clip,
    length: u64,
}

// Only one decoder. Only the small lighting envelopes survive a track swap.
// Both allocation and destruction of the large PCM buffers stay off the
// callback. A fast sequence of practice picks coalesces to its last request.
pub(super) struct Library {
    pub scores: ArrayQueue<Score>,
    ready: ArrayQueue<Song>,
    retired: ArrayQueue<Song>,
    pub clocks: [OnceLock<(Clock, u64)>; TRACKS.len()],
}
impl Default for Library {
    fn default() -> Self {
        Self {
            scores: ArrayQueue::new(1),
            ready: ArrayQueue::new(1),
            retired: ArrayQueue::new(1),
            clocks: Default::default(),
        }
    }
}
impl Library {
    fn load(&self, id: usize, rate: u32) {
        match Clip::decode(TRACKS[id]) {
            Ok(audio) => {
                let length = audio.length(rate);
                self.clocks[id].get_or_init(|| (Clock::analyze(id, &audio.0), length));
                self.ready.force_push(Song { id, audio, length });
            }
            Err(err) => eprintln!("Cannot play {}: {err}", TRACK_NAMES[id]),
        }
    }
    pub fn loader(self: &Arc<Self>, rate: u32) -> std::io::Result<mpsc::Sender<usize>> {
        let (tx, rx) = mpsc::channel();
        let library = self.clone();
        std::thread::Builder::new()
            .name("bay-music".into())
            .spawn(move || loop {
                library.retired.pop();
                match rx.recv_timeout(std::time::Duration::from_millis(100)) {
                    Ok(id) => library.load(rx.try_iter().last().unwrap_or(id), rate),
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            })?;
        Ok(tx)
    }
}

const BED_GAIN: f32 = 0.55;
const STING_GAIN: f32 = BED_GAIN * 0.5011872; // −6 dB from the music bus
struct Voice {
    id: Sting,
    pos: u64,
    gain: f32,
}
pub(super) struct Music {
    library: Arc<Library>,
    bank: [Option<Clip>; 7],
    score: Score,
    song: Option<Song>,
    gain: f32,
    pub cursor: u64,
    current: Option<Voice>,
    tail: Option<Voice>,
    fade: f32,
    rate: u32,
    congestion: Congestion,
}
impl Music {
    pub fn new(library: Arc<Library>, rate: u32) -> Self {
        use Sting::*;
        let bank = [Clear, Refit, Lost, Complete, Broke, Time, Unlock].map(|id| {
            Clip::decode(id.bytes())
                .map_err(|err| eprintln!("Stinger {id:?}: {err}"))
                .ok()
        });
        Self {
            library,
            score: Score::default(),
            bank,
            song: None,
            gain: 0.,
            cursor: 0,
            current: None,
            tail: None,
            fade: 1. / (0.45 * rate as f32),
            rate,
            congestion: Congestion::new(rate),
        }
    }

    pub fn begin_buffer(&mut self) {
        if let Some(next) = self.library.scores.pop() {
            // A retry may select the same track without a menu buffer.
            if next.take != 0
                && next.take != self.score.take
                && self.song.as_ref().is_some_and(|song| song.id == next.track)
            {
                self.cursor = 0;
                self.gain = 0.;
                self.congestion.reset();
            }
            if self.score.sting != next.sting {
                self.tail = self.current.take();
                self.current = next.sting.map(|id| Voice {
                    id,
                    pos: 0,
                    gain: 0.,
                });
                if let Some(previous) = self.score.sting {
                    if !matches!(previous, Sting::Broke | Sting::Time) {
                        self.congestion.reset();
                        self.cursor = 0;
                        self.gain = 0.;
                    }
                }
            }
            self.congestion.set(f32::from(next.pressure) * 0.5);
            self.score = next;
        }
        // Single producer on retired, single consumer on ready. If cleanup
        // is behind, defer the swap instead of freeing a buffer here.
        if self.gain == 0. && self.library.retired.is_empty() {
            if let Some(song) = self.library.ready.pop() {
                let old = if song.id == self.score.track {
                    self.cursor = 0;
                    self.song.replace(song)
                } else {
                    Some(song)
                };
                if let Some(song) = old {
                    let _ = self.library.retired.push(song);
                }
            }
        }
    }

    pub fn take(&self) -> u8 {
        self.score.take
    }
    pub fn playing(&self) -> Option<usize> {
        self.song.as_ref().filter(|_| self.gain > 0.).map(|s| s.id)
    }

    pub fn output(&mut self, paused: bool, muted: bool) -> Option<Buses> {
        if paused {
            return None;
        }
        let frame = self.sample();
        (!muted).then_some(frame)
    }

    fn sample(&mut self) -> Buses {
        let play = match self.score.sting {
            None => true,
            Some(Sting::Broke) => self.current.is_none(),
            _ => false,
        };
        let mut bed = [0.; 2];
        if let Some(song) = &self.song {
            let wanted = song.id == self.score.track;
            self.gain = if play && wanted {
                (self.gain + self.fade).min(1.)
            } else {
                (self.gain - self.fade).max(0.)
            };
            if self.gain > 0. && (self.score.take == 0 || self.cursor < song.length) {
                bed = song
                    .audio
                    .sample(self.cursor % song.length, self.rate)
                    .map(|x| x * self.gain * BED_GAIN);
            }
            if self.gain > 0. || self.score.sting == Some(Sting::Broke) {
                self.cursor += 1;
            }
        }
        // Filter the bed before adding stingers. The machinery stays on the FX bus.
        let mut out = self.congestion.process(bed);
        for (channel, step) in [(&mut self.current, self.fade), (&mut self.tail, -self.fade)] {
            if let Some(v) = channel {
                v.gain = (v.gain + step).clamp(0., 1.);
                if let Some(clip) = &self.bank[v.id as usize] {
                    if v.gain > 0. && v.pos < clip.length(self.rate) {
                        let sample = clip.sample(v.pos, self.rate);
                        for (channel, value) in out.music.iter_mut().zip(sample) {
                            *channel += value * STING_GAIN * v.gain;
                        }
                        v.pos += 1;
                        continue;
                    }
                }
                *channel = None;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draft::Hazard;
    use crate::session::{Action, Session};

    fn route(scene: &Scene, session: Option<Session>) -> Score {
        Score::for_scene(
            scene,
            &View {
                session,
                practice_track: 8,
                pointer: None,
                hovered: None,
                draft: None,
                beat: Default::default(),
                time: 0.,
                paused: false,
                muted: false,
                fx: true,
            },
        )
    }

    #[test]
    fn scene_changes_match_the_sale_and_the_verdict() {
        let mut session = Session::new(140);
        for bay in 1..=4 {
            let scene = Scene {
                seconds: 180,
                ..Scene::default()
            };
            assert_eq!(route(&scene, Some(session)).track, bay - 1);
            let sold = Scene {
                over: true,
                won: true,
                funds: 1500,
                lines: 10,
                ..scene
            };
            session.observe(&sold, 0.);
            let score = route(&sold, Some(session));
            assert_eq!(
                score.sting,
                Some([Sting::Clear, Sting::Clear, Sting::Refit, Sting::Complete][bay - 1])
            );
            if bay == 3 {
                session.dispatch(Action::Add, 0.);
                session.dispatch(Action::Confirm, 0.);
                assert_eq!(score, route(&sold, Some(session)));
            }
            if bay != 4 {
                session.dispatch(Action::Select(Hazard::Time), 0.);
                assert!(session.dispatch(Action::Confirm, 0.));
            }
        }
        let mut s = Scene {
            overloaded: true,
            broke: true,
            seconds: 90,
            ..Scene::default()
        };
        assert_eq!(
            route(&s, None),
            Score {
                track: 8,
                take: 0,
                pressure: 1,
                sting: Some(Sting::Broke)
            }
        );
        s.severe = true;
        s.seconds = 0;
        s.settling = true;
        s.broke = false;
        assert_eq!(route(&s, None).sting, None);
        s.overtime = true;
        assert_eq!(route(&s, None).pressure, 2);
        assert_eq!(route(&s, None).sting, Some(Sting::Time));
        s.over = true;
        assert_eq!(
            route(&s, None),
            Score {
                track: 8,
                take: 0,
                pressure: 0,
                sting: Some(Sting::Lost)
            }
        );
    }

    #[test]
    fn shipped_songs_reach_the_mixer_and_drive_their_own_clock() {
        let library = Arc::new(Library::default());
        let mut m = Music::new(library.clone(), 48000);
        let loader = library.loader(48000).unwrap();
        assert_eq!(TRACKS.len(), 14);
        assert!(m.bank.iter().all(|v| v
            .as_ref()
            .is_some_and(|c| c.0.iter().any(|p| p[0].abs() > 0.1))));
        for (id, name) in TRACK_NAMES.iter().enumerate() {
            library.scores.force_push(Score {
                track: id,
                ..Score::default()
            });
            loader.send(id).unwrap();
            m.begin_buffer();
            for _ in 0..24000 {
                m.sample();
            }
            let timeout = std::time::Instant::now() + std::time::Duration::from_secs(10);
            loop {
                m.begin_buffer();
                if m.song.as_ref().is_some_and(|s| s.id == id) {
                    break;
                }
                assert!(
                    std::time::Instant::now() < timeout,
                    "track {id} did not load"
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let (clock, n) = library.clocks[id].get().unwrap();
            if id < 10 {
                let mut changes = vec![];
                let mut peak = None;
                let mut last = 0.;
                let mut previous = f32::NEG_INFINITY;
                let mut strongest = [0_f32; 3];
                for tenth in 0..*n / 4800 {
                    let beat = clock.read(id, Some(tenth * 4800), 48000, *n);
                    assert!(beat.position > previous);
                    previous = beat.position;
                    let d = beat.dynamics;
                    for (max, value) in strongest.iter_mut().zip([d.bass, d.mid, d.treble]) {
                        *max = max.max(value);
                    }
                    assert!([d.hit, d.change, d.build, d.peak, d.bass, d.mid, d.treble]
                        .iter()
                        .all(|v| (0.0..=1.0).contains(v)));
                    if d.change > last {
                        changes.push(tenth / 10);
                    }
                    last = d.change;
                    if d.peak == 1. && peak.is_none() {
                        peak = Some(tenth as f32 * 0.1);
                    }
                }
                eprintln!("{} peak {:?}s transitions {:?}", name, peak, changes);
                assert!(strongest.iter().all(|v| *v > 0.55), "{name} {strongest:?}");
                assert!(peak.is_some() && changes.len() >= 3);
                let ticks = (*n * 120).div_ceil(48000);
                assert_eq!(
                    m.song.as_ref().unwrap().audio.0.len(),
                    crate::tempo::FRAMES[id] as usize
                );
                assert_eq!(ticks, u64::from(crate::tempo::ticks(id as u8 + 1)));
            }
            if let 8 | 9 = id {
                let seconds = if id == 8 { 104.73 } else { 179.73 };
                assert!((*n as f64 / 48000. - seconds).abs() < 0.1);
            }
            assert!(clock.read(id, Some(*n - 1), 48000, *n).phase.is_finite());
            assert!(clock.energy.iter().any(|e| *e > 0.9));
            for _ in 0..24000 {
                m.sample();
            }
            assert_eq!(m.playing(), Some(id));
            assert_eq!(m.gain, 1.);
        }
    }

    #[test]
    fn one_shot_bed_stops_at_the_end_and_retries_from_zero() {
        let library = Arc::new(Library::default());
        let mut m = Music::new(library.clone(), 44100);
        library.load(0, 44100);
        library.scores.force_push(Score {
            take: 1,
            ..Default::default()
        });
        m.begin_buffer();
        m.cursor = m.song.as_ref().unwrap().length;
        m.gain = 1.;
        for _ in 0..512 {
            assert_eq!(m.sample().music, [0.; 2]);
        }
        library.scores.force_push(Score {
            take: 2,
            ..Default::default()
        });
        m.begin_buffer();
        assert_eq!(m.cursor, 0);
        assert_eq!(m.output(true, false), None);
        assert_eq!(m.cursor, 0);
        m.output(false, true);
        assert_eq!(m.cursor, 1);
    }
    #[test]
    fn stingers_replace_the_song_once_and_rescue_returns_in_time() {
        let library = Arc::new(Library::default());
        let mut m = Music::new(library.clone(), 44100);
        library.load(0, 44100);
        let cue = |sting| {
            library.scores.force_push(Score {
                sting,
                ..Score::default()
            });
        };
        m.begin_buffer();
        for _ in 0..24000 {
            m.sample();
        }
        assert_eq!(m.output(true, false), None);
        assert_eq!(m.cursor, 24000);
        assert_eq!(m.output(false, true), None);
        assert_eq!(m.cursor, 24001);
        let before = m.cursor;
        cue(Some(Sting::Broke));
        m.begin_buffer();
        for _ in 0..24000 {
            m.sample();
        }
        assert_eq!(m.gain, 0.);
        assert_eq!(m.cursor, before + 24000);
        cue(None);
        m.begin_buffer();
        for _ in 0..24000 {
            m.sample();
        }
        assert_eq!(m.cursor, before + 48000);
        assert_eq!(m.gain, 1.);
        cue(Some(Sting::Refit));
        m.begin_buffer();
        for _ in 0..24000 {
            m.sample();
        }
        assert_eq!(m.gain, 0.);
        cue(Some(Sting::Refit));
        m.begin_buffer();
        assert_eq!(m.current.as_ref().unwrap().pos, 24000);
        let mut energy = 0.;
        for _ in 0..44100 {
            energy += m.sample().music[0].abs();
        }
        assert!(energy > 1.);
        let end = m.bank[Sting::Refit as usize]
            .as_ref()
            .unwrap()
            .length(44100);
        m.current.as_mut().unwrap().pos = end;
        for _ in 0..44100 {
            m.sample();
        }
        assert!(m.current.is_none());
        assert_eq!(m.gain, 0.);
        cue(None);
        m.begin_buffer();
        assert_eq!(m.cursor, 0);
    }
}
