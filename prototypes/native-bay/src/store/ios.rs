// The Xcode application links the RevenueCat bridge alongside the Rust archive.
unsafe extern "C" {
    fn tetrilaunch_store_poll(action: i32) -> i32;
}

pub(super) fn poll(_el: &winit::event_loop::ActiveEventLoop, action: i32) -> i32 {
    // SAFETY: Called synchronously from winit's main-thread event loop. Only
    // scalar values cross the ABI. Swift owns all outstanding SDK requests.
    unsafe { tetrilaunch_store_poll(action) }
}

pub(super) fn price(refresh: bool) -> String {
    unsafe extern "C" {
        fn tetrilaunch_store_price(refresh: i32, dest: *mut u8, capacity: i32) -> i32;
    }
    let mut buf = [0; 96];
    // SAFETY: Synchronous on the same UIKit thread as poll. Swift copies
    // at most capacity bytes and never retains this pointer.
    let n = unsafe { tetrilaunch_store_price(refresh.into(), buf.as_mut_ptr(), buf.len() as i32) };
    buf.get(..n as usize)
        .and_then(|v| std::str::from_utf8(v).ok())
        .unwrap_or_default()
        .to_owned()
}
