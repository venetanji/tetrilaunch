// The Xcode application links the RevenueCat bridge alongside the Rust archive.
unsafe extern "C" {
    fn tetrilaunch_store_poll(action: i32) -> i32;
}

pub(super) fn poll(_el: &winit::event_loop::ActiveEventLoop, action: i32) -> i32 {
    // SAFETY: Called synchronously from winit's main-thread event loop. Only
    // scalar values cross the ABI. Swift owns all outstanding SDK requests.
    unsafe { tetrilaunch_store_poll(action) }
}
