// Same four sensations as app/src/lib/platform.ts. These consume gameplay
// events directly, before sound muting, voice limits or impact ducking.
use crate::{Cue, Event};
use gilrs::{
    ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Repeat, Replay, Ticks},
    GamepadId, Gilrs,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pulse {
    Tap,
    Impact,
    Success,
    Ready,
}

impl Pulse {
    // A single motor can't play stacked impacts. Collapse simultaneous line
    // clears and give the ready detent priority over stray impacts.
    pub fn collect(pending: &mut Option<Self>, events: &[Event]) -> Option<Self> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Shot => Some(Self::Tap),
                Event::BondBreak(..)
                | Event::Blast(..)
                | Event::Volatile(..)
                | Event::Sound(Cue::PieceLost | Cue::Broke | Cue::TimeUp) => Some(Self::Impact),
                Event::Clear { .. } | Event::Sound(Cue::Settle) => Some(Self::Success),
                Event::Sound(Cue::ReloadReady) => Some(Self::Ready),
                // Ordinary impacts and joint fractures never buzzed in the original.
                _ => None,
            })
            .chain(pending.take())
            .max()
    }

    // Low-frequency motor, high-frequency motor, duration in milliseconds.
    pub(super) fn motors(self) -> (u16, u16, u32) {
        match self {
            Self::Ready => (0, 14000, 50),
            Self::Tap => (6500, 22000, 50),
            Self::Impact => (37000, 19000, 100),
            Self::Success => (18000, 32000, 50),
        }
    }
}

#[derive(Default)]
pub struct Pad {
    active: Option<GamepadId>,
    playing: Option<Effect>,
}

impl Pad {
    pub fn select(&mut self, id: GamepadId) {
        if self.active != Some(id) {
            self.stop();
            self.active = Some(id);
        }
    }
    pub fn deselect(&mut self) {
        self.stop();
        self.active = None;
    }
    pub fn disconnect(&mut self, id: GamepadId) {
        if self.active == Some(id) {
            self.deselect();
        }
    }
    pub fn stop(&mut self) {
        if let Some(effect) = self.playing.take() {
            let _ = effect.stop();
        }
    }
    pub fn play(
        &mut self,
        pulse: Pulse,
        pads: &mut Gilrs,
        #[cfg(feature = "steam")] steam: Option<&mut crate::steam::Session>,
    ) {
        let Some(id) = self.active else { return };
        let Some(device) = pads.connected_gamepad(id) else {
            return;
        };
        self.stop();
        #[cfg(feature = "steam")]
        if pads.gamepads().count() == 1
            && steam.is_some_and(|sdk| sdk.haptic(pulse, device.is_ff_supported()))
        {
            return;
        }
        if !device.is_ff_supported() {
            return;
        }
        let (low, high, duration) = pulse.motors();
        let mut effect = EffectBuilder::new();
        effect.gamepads(&[id]);
        // gilrs schedules in 50 ms ticks. Keep the replay period longer
        // than the whole effect so the last mixer tick cannot retrigger it.
        let mut beat = |start, strong, weak| {
            for kind in [
                BaseEffectType::Strong { magnitude: strong },
                BaseEffectType::Weak { magnitude: weak },
            ] {
                effect.add_effect(BaseEffect {
                    kind,
                    scheduling: Replay {
                        after: Ticks::from_ms(start),
                        play_for: Ticks::from_ms(duration),
                        with_delay: Ticks::from_ms(250),
                    },
                    ..Default::default()
                });
            }
        };
        beat(0, low, high);
        if pulse == Pulse::Success {
            beat(100, low / 2, high / 4 * 3);
        }
        let end = if pulse == Pulse::Success {
            150
        } else {
            duration
        };
        effect.repeat(Repeat::For(Ticks::from_ms(end)));
        if let Ok(handle) = effect.finish(pads) {
            if handle.play().is_ok() {
                // The handle owns the effect. Dropping it cancels queued beats.
                self.playing = Some(handle);
            }
        }
    }
}

#[cfg(target_os = "ios")]
#[allow(deprecated)] // Support iOS versions before the view-based constructors.
pub fn phone(pulse: Pulse, _: &winit::event_loop::ActiveEventLoop) {
    use objc2_foundation::MainThreadMarker;
    use objc2_ui_kit::{
        UIImpactFeedbackGenerator, UIImpactFeedbackStyle, UINotificationFeedbackGenerator,
        UINotificationFeedbackType, UISelectionFeedbackGenerator,
    };
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    // SAFETY: All generators are created, triggered and released during the
    // same UIKit main-thread event. No UIKit objects cross threads.
    unsafe {
        match pulse {
            Pulse::Ready => UISelectionFeedbackGenerator::new(main).selectionChanged(),
            Pulse::Success => UINotificationFeedbackGenerator::new(main)
                .notificationOccurred(UINotificationFeedbackType::Success),
            Pulse::Tap | Pulse::Impact => {
                let style = if pulse == Pulse::Tap {
                    UIImpactFeedbackStyle::Light
                } else {
                    UIImpactFeedbackStyle::Medium
                };
                UIImpactFeedbackGenerator::initWithStyle(main.alloc(), style).impactOccurred();
            }
        }
    }
}

#[cfg(target_os = "android")]
pub fn phone(pulse: Pulse, el: &winit::event_loop::ActiveEventLoop) {
    use jni::{
        objects::{JObject, JValue},
        JavaVM,
    };
    use winit::platform::android::ActiveEventLoopExtAndroid;

    let app = el.android_app();
    // SAFETY: the NativeActivity owns both handles throughout this callback.
    // The activity is a borrowed global reference, never deleted here.
    let Ok(vm) = (unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result: jni::errors::Result<()> = env.with_local_frame(16, |env| {
        let service = env.new_string("vibrator")?;
        let vibrator = env
            .call_method(
                &activity,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&service)],
            )?
            .l()?;
        if vibrator.is_null() || !env.call_method(&vibrator, "hasVibrator", "()Z", &[])?.z()? {
            return Ok(());
        }
        let modern = env
            .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
            .i()?
            >= 26
            && env
                .call_method(&vibrator, "hasAmplitudeControl", "()Z", &[])?
                .z()?;
        let (times, levels) = android_pattern(pulse, modern);
        let timing = env.new_long_array(times.len() as i32)?;
        env.set_long_array_region(&timing, 0, times)?;
        if modern {
            let amplitudes = env.new_int_array(levels.len() as i32)?;
            env.set_int_array_region(&amplitudes, 0, levels)?;
            let effect = env
                .call_static_method(
                    "android/os/VibrationEffect",
                    "createWaveform",
                    "([J[II)Landroid/os/VibrationEffect;",
                    &[
                        JValue::Object(&timing),
                        JValue::Object(&amplitudes),
                        JValue::Int(-1),
                    ],
                )?
                .l()?;
            env.call_method(
                &vibrator,
                "vibrate",
                "(Landroid/os/VibrationEffect;)V",
                &[JValue::Object(&effect)],
            )?;
        } else {
            env.call_method(
                &vibrator,
                "vibrate",
                "([JI)V",
                &[JValue::Object(&timing), JValue::Int(-1)],
            )?;
        }
        Ok(())
    });
    if result.is_err() {
        // A denied vibration must not poison the next JNI call.
        let _ = env.exception_clear();
    }
}

// Match the original Capacitor Android timings, including its fallback
// for motors without amplitude control. Selection is heavier than light on Android.
#[cfg(any(target_os = "android", test))]
fn android_pattern(pulse: Pulse, amplitude: bool) -> (&'static [i64], &'static [i32]) {
    match pulse {
        Pulse::Tap | Pulse::Ready if !amplitude => (&[0, 20], &[]),
        Pulse::Tap | Pulse::Ready => (&[0, 50], &[0, 110]),
        Pulse::Impact => (&[0, 43], &[0, 180]),
        Pulse::Success => (&[0, 35, 65, 21], &[0, 250, 0, 180]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_cues_are_separate_from_collision_noise() {
        let mut pending = None;
        for (event, expected) in [
            (Event::Shot, Pulse::Tap),
            (Event::BondBreak(1., 1.), Pulse::Impact),
            (Event::Blast(1., 1.), Pulse::Impact),
            (Event::Volatile(1., 1.), Pulse::Impact),
            (Event::Sound(Cue::Broke), Pulse::Impact),
            (Event::Sound(Cue::TimeUp), Pulse::Impact),
            (Event::Sound(Cue::PieceLost), Pulse::Impact),
            (Event::Sound(Cue::Settle), Pulse::Success),
            (
                Event::Clear {
                    y: 0.,
                    slots: 10,
                    pay: 1,
                    grade: "",
                },
                Pulse::Success,
            ),
            (Event::Sound(Cue::ReloadReady), Pulse::Ready),
        ] {
            assert_eq!(Pulse::collect(&mut pending, &[event]), Some(expected));
        }
        assert_eq!(
            Pulse::collect(
                &mut pending,
                &[
                    Event::Impact(1., 1.),
                    Event::Snap(2., 2.),
                    Event::Sound(Cue::PressStroke)
                ]
            ),
            None
        );
        pending = Some(Pulse::Tap);
        assert_eq!(
            Pulse::collect(
                &mut pending,
                &[Event::Volatile(1., 1.), Event::Sound(Cue::ReloadReady)]
            ),
            Some(Pulse::Ready)
        );
        assert_eq!(Pulse::collect(&mut pending, &[]), None);
    }
    #[test]
    fn ready_is_the_lightest_effect_and_phone_patterns_match_capacitor() {
        assert_eq!(
            android_pattern(Pulse::Ready, true),
            android_pattern(Pulse::Tap, true)
        );
        assert_eq!(android_pattern(Pulse::Ready, false).0, &[0, 20]);
        assert_eq!(android_pattern(Pulse::Ready, true).1, &[0, 110]);
        assert_eq!(android_pattern(Pulse::Impact, true).1, &[0, 180]);
        assert_eq!(android_pattern(Pulse::Success, true).0, &[0, 35, 65, 21]);
        let (low, high, ms) = Pulse::Ready.motors();
        assert_eq!(low, 0);
        for other in [Pulse::Tap, Pulse::Impact, Pulse::Success] {
            let (a, b, duration) = other.motors();
            assert!(a > low && b > high && duration >= ms);
        }
    }
}
