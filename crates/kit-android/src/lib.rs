#![cfg(target_os = "android")]

use jni::objects::{JClass, JString};
use jni::{EnvUnowned, JavaVM, errors::Error, errors::ThrowRuntimeExAndDefault};
use jni::{jni_sig, jni_str};

use kit_core::{Op, View};

unsafe extern "C" {
    safe fn kit_main();
}

pub fn run<V: View>(app: fn() -> V) {
    let vm = JavaVM::singleton().unwrap();
    let host = move |op| {
        let (name, id, value) = match op {
            Op::Add(id, kind) => (jni_str!("add"), id, format!("{kind:?}")),
            Op::Text(id, text) => (jni_str!("text"), id, text),
            Op::Count(id, count) => (jni_str!("count"), id, count.to_string()),
        };
        vm.attach_current_thread(|env| {
            let value = env.new_string(value)?;
            let args = [(id as i32).into(), (&value).into()];
            let signature = jni_sig!("(ILjava/lang/String;)V");
            env.call_static_method(jni_str!("dev/kit/Kit"), name, signature, &args)?;
            Ok::<_, Error>(())
        })
        .unwrap()
    };
    kit_core::start(host, app);
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_kit_Kit_start(mut env: EnvUnowned, _: JClass) {
    env.with_env(|_| {
        kit_main();
        Ok::<_, Error>(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_kit_Kit_tap(mut env: EnvUnowned, _: JClass, id: i32) {
    env.with_env(|_| {
        kit_core::tap(id as usize);
        Ok::<_, Error>(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
extern "system" fn Java_dev_kit_Kit_row<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass,
    id: i32,
    index: i32,
) -> JString<'a> {
    env.with_env(|env| env.new_string(kit_core::row(id as usize, index as usize)))
        .resolve::<ThrowRuntimeExAndDefault>()
}
