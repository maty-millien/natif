use jni::{JavaVM, errors::Error, jni_sig, jni_str, strings::JNIStr};

pub fn swap(machine: &JavaVM, restart: impl FnOnce()) {
    let call = |name: &JNIStr| {
        machine.attach_current_thread(|env| {
            env.call_static_method(jni_str!("dev/natif/Live"), name, jni_sig!("()V"), &[])?;
            Ok::<_, Error>(())
        })
    };
    call(jni_str!("keep")).unwrap();
    restart();
    call(jni_str!("restore")).unwrap();
}
