// Android 15+ draws the NativeActivity surface underneath the system UI.
// Keep one drawable-pixel rectangle for both the viewport and inverse touches.
#[derive(Clone, Copy, Default)]
pub(super) struct Insets {
    window: [u32; 2],
    edges: [u32; 4],
}

impl Insets {
    pub(super) fn content(self, w: u32, h: u32) -> [u32; 4] {
        let [left, top, right, bottom] = self.edges;
        let [width, height] = self.window;
        // WindowMetrics includes the system bars. Some devices already
        // exclude them from the surface. Never subtract that space twice.
        let axis = |size: u32, window: u32, start: u32, end: u32| {
            if size == window && start < size.saturating_sub(end) {
                (start, size - start - end)
            } else {
                (0, size)
            }
        };
        let (x, width) = axis(w, width, left, right);
        let (y, height) = axis(h, height, top, bottom);
        [x, y, width, height]
    }
}

#[cfg(target_os = "android")]
pub(super) fn with_activity<T>(
    el: &winit::event_loop::ActiveEventLoop,
    f: impl FnOnce(&mut jni::JNIEnv<'_>, &jni::objects::JObject<'_>) -> jni::errors::Result<T>,
) -> Option<T> {
    use jni::{objects::JObject, JavaVM};
    use winit::platform::android::ActiveEventLoopExtAndroid;
    let app = el.android_app();
    // SAFETY: NativeActivity owns both handles throughout this callback.
    // The activity is a borrowed global reference, never deleted here.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result = env.with_local_frame(16, |env| f(env, &activity));
    if result.is_err() {
        let _ = env.exception_clear();
    }
    result.ok()
}

#[cfg(target_os = "android")]
pub(super) fn read(el: &winit::event_loop::ActiveEventLoop) -> Insets {
    use jni::objects::JValue;
    with_activity(el, |env, activity| {
        if env
            .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
            .i()?
            < 30
        {
            // Older fullscreen activities are laid out above the navigation bar.
            return Ok(Insets::default());
        }
        let manager = env
            .call_method(
                activity,
                "getWindowManager",
                "()Landroid/view/WindowManager;",
                &[],
            )?
            .l()?;
        let metrics = env
            .call_method(
                &manager,
                "getCurrentWindowMetrics",
                "()Landroid/view/WindowMetrics;",
                &[],
            )?
            .l()?;
        let bounds = env
            .call_method(&metrics, "getBounds", "()Landroid/graphics/Rect;", &[])?
            .l()?;
        let system = env
            .call_method(
                &metrics,
                "getWindowInsets",
                "()Landroid/view/WindowInsets;",
                &[],
            )?
            .l()?;
        // Reserve the stable bar and cutout, not the much larger gesture
        // region. A transient swipe must never rescale a shot mid-drag.
        let types = "android/view/WindowInsets$Type";
        let mask = env
            .call_static_method(types, "navigationBars", "()I", &[])?
            .i()?
            | env
                .call_static_method(types, "displayCutout", "()I", &[])?
                .i()?;
        let insets = env
            .call_method(
                &system,
                "getInsetsIgnoringVisibility",
                "(I)Landroid/graphics/Insets;",
                &[JValue::Int(mask)],
            )?
            .l()?;
        let window = [
            env.call_method(&bounds, "width", "()I", &[])?.i()? as u32,
            env.call_method(&bounds, "height", "()I", &[])?.i()? as u32,
        ];
        let mut edges = [0; 4];
        for (edge, name) in edges.iter_mut().zip(["left", "top", "right", "bottom"]) {
            *edge = env.get_field(&insets, name, "I")?.i()?.max(0) as u32;
        }
        Ok(Insets { window, edges })
    })
    .unwrap_or_default()
}

#[test]
fn oneplus_footer_and_touch_targets_clear_the_navigation_bar() {
    for (left, right) in [(120, 0), (0, 120), (0, 0)] {
        let area = Insets {
            window: [2376, 1080],
            edges: [left, 0, right, 48],
        };
        let content = area.content(2376, 1080);
        assert_eq!(content, [left, 0, 2376 - left - right, 1032]);
        for rail in [false, true] {
            let bounds @ [x, y, w, h] = crate::content_field(content, rail);
            let scale = w / 1280.;
            let end = if rail { 1280. + crate::RAIL } else { 1280. };
            assert!(x >= left as f32 && x + end * scale <= (2376 - right) as f32 + 0.001);
            assert!(y + h <= 1032.001 && (h / 720. - scale).abs() < 0.0001);
            assert!(crate::field_point(bounds, 1188., 1050.)[1] > 720.);
            if rail {
                for (row, command) in [(108., 11), (356., 1), (522., 2)] {
                    let [u, v] = crate::field_point(bounds, x + 1364. * scale, y + row * scale);
                    assert_eq!(crate::art::touch_command(u, v), Some(command));
                }
            }
        }
    }
}

#[test]
fn android_side_buttons_and_already_inset_surfaces_keep_their_space() {
    let area = Insets {
        window: [1920, 1080],
        edges: [0, 0, 144, 0],
    };
    assert_eq!(area.content(1920, 1080), [0, 0, 1776, 1080]);
    assert_eq!(area.content(1776, 1080), [0, 0, 1776, 1080]);
    assert_eq!(Insets::default().content(1920, 1080), [0, 0, 1920, 1080]);
}
