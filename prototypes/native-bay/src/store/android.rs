// GameActivity owns the Play SDK and posts work to Android's main looper.
// This call only submits an action or consumes a completed result.
pub(super) fn poll(el: &winit::event_loop::ActiveEventLoop, action: i32) -> i32 {
    crate::android::with_activity(el, |env, activity| {
        env.call_method(
            activity,
            "pollStore",
            "(I)I",
            &[jni::objects::JValue::Int(action)],
        )?
        .i()
    })
    .unwrap_or(4)
}
