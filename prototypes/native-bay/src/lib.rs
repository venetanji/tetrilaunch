// Both platform launchers use the same game and asset graph as the desktop
// executable. Avoid a second copy of the game in desktop builds.
#![cfg(any(target_os = "android", target_os = "ios"))]
include!("main.rs");

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::{activity::WindowManagerFlags, EventLoopBuilderExtAndroid};
    app.set_window_flags(
        WindowManagerFlags::FULLSCREEN | WindowManagerFlags::KEEP_SCREEN_ON,
        WindowManagerFlags::empty(),
    );
    let event_loop = EventLoop::builder().with_android_app(app).build().unwrap();
    launch(event_loop);
}

#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn tetrilaunch_main() {
    launch(EventLoop::new().unwrap());
}
