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

pub(super) fn price(el: &winit::event_loop::ActiveEventLoop, refresh: bool) -> String {
    crate::android::with_activity(el, |env, activity| {
        let result = env
            .call_method(
                activity,
                "storePrice",
                "(Z)Ljava/lang/String;",
                &[jni::objects::JValue::Bool(refresh.into())],
            )?
            .l()?;
        let string = jni::objects::JString::from(result);
        let price: String = env.get_string(&string)?.into();
        Ok(price)
    })
    .unwrap_or_default()
}
