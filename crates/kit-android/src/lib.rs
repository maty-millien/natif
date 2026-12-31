#![cfg(target_os = "android")]

use std::ffi::{CString, c_char, c_int};

use jni::objects::{JByteArray, JClass, JObject};
use jni::{Env, EnvUnowned, JavaVM, errors::Error, errors::ThrowRuntimeExAndDefault};
use jni::{jni_sig, jni_str};
use kit_core::{Host, Op, Response, Store, View};
use serde_json::{Value, json};

const ERROR: c_int = 6;

unsafe extern "C" {
    safe fn kit_main();
}

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

struct Android(JavaVM);

impl Android {
    fn with<T>(&self, action: impl FnOnce(&mut Env) -> Result<T, Error>) -> T {
        self.0.attach_current_thread(action).unwrap()
    }
}

impl Host for Android {
    fn apply(&self, ops: Vec<Op>) {
        let batch = Value::from_iter(ops.into_iter().map(encode)).to_string();
        self.with(|env| {
            let batch = env.byte_array_from_slice(batch.as_bytes())?;
            env.call_static_method(
                jni_str!("dev/kit/Kit"),
                jni_str!("apply"),
                jni_sig!("([B)V"),
                &[(&batch).into()],
            )?;
            Ok(())
        })
    }

    fn load(&self, store: Store, key: &str) -> Option<String> {
        self.with(|env| {
            let key = env.byte_array_from_slice(key.as_bytes())?;
            let value = env
                .call_static_method(
                    jni_str!("dev/kit/Storage"),
                    jni_str!("load"),
                    jni_sig!("(Z[B)[B"),
                    &[(store == Store::Secret).into(), (&key).into()],
                )?
                .l()?;
            if value.is_null() {
                return Ok(None);
            }
            let value = env.cast_local::<JByteArray>(value)?;
            Ok(String::from_utf8(env.convert_byte_array(&value)?).ok())
        })
    }

    fn save(&self, store: Store, key: &str, value: Option<&str>) {
        self.with(|env| {
            let key = env.byte_array_from_slice(key.as_bytes())?;
            let value: JObject = match value {
                Some(value) => env.byte_array_from_slice(value.as_bytes())?.into(),
                None => JObject::null(),
            };
            env.call_static_method(
                jni_str!("dev/kit/Storage"),
                jni_str!("save"),
                jni_sig!("(Z[B[B)V"),
                &[
                    (store == Store::Secret).into(),
                    (&key).into(),
                    (&value).into(),
                ],
            )?;
            Ok(())
        })
    }
}

fn encode(op: Op) -> Value {
    match op {
        Op::Rows(id, keys) => {
            let keys: Vec<i64> = keys.into_iter().map(u64::cast_signed).collect();
            json!({ "Rows": [id, keys] })
        }
        op => serde_json::to_value(op).unwrap(),
    }
}

pub fn run<V: View + 'static>(app: fn() -> V) {
    std::panic::set_hook(Box::new(|panic| {
        let text = CString::new(panic.to_string().replace('\0', "")).unwrap();
        unsafe { __android_log_write(ERROR, c"kit".as_ptr(), text.as_ptr()) };
    }));
    kit_core::start(Android(JavaVM::singleton().unwrap()), app);
}

macro_rules! export {
    ($($java:ident($env:ident $(, $name:ident: $type:ty)*) $(-> $result:ty)? $body:block)+) => {
        $(#[unsafe(no_mangle)]
        extern "system" fn $java<'a>(mut env: EnvUnowned<'a>, _: JClass<'a> $(, $name: $type)*) $(-> $result)? {
            env.with_env(|$env| Ok::<_, Error>($body)).resolve::<ThrowRuntimeExAndDefault>()
        })+
    };
}

export! {
    Java_dev_kit_Kit_start(_env) { kit_main() }
    Java_dev_kit_Kit_tap(_env, id: i32) { kit_core::tap(id as usize) }
    Java_dev_kit_Kit_input(env, id: i32, text: JByteArray<'a>) {
        kit_core::input(id as usize, read(env.convert_byte_array(&text)?))
    }
    Java_dev_kit_Kit_submitted(_env, id: i32) { kit_core::submitted(id as usize) }
    Java_dev_kit_Kit_toggled(_env, id: i32, on: bool) { kit_core::toggled(id as usize, on) }
    Java_dev_kit_Kit_chosen(_env, id: i32, index: i32) {
        kit_core::chosen(id as usize, index as usize)
    }
    Java_dev_kit_Kit_slid(_env, id: i32, value: f64) { kit_core::slid(id as usize, value) }
    Java_dev_kit_Kit_replied(env, id: i32, ok: bool, text: JByteArray<'a>) {
        let text = read(env.convert_byte_array(&text)?);
        kit_core::replied(id as usize, if ok { Ok(text) } else { Err(text) })
    }
    Java_dev_kit_Kit_row(_env, list: i32, index: i32) -> i32 {
        kit_core::row(list as usize, index as usize) as i32
    }
    Java_dev_kit_Kit_freeRow(_env, row: i32) { kit_core::free_row(row as usize) }
    Java_dev_kit_Kit_popped(_env) { kit_core::popped() }
    Java_dev_kit_Kit_panelClosed(_env) { kit_core::panel_closed() }
    Java_dev_kit_Kit_selected(_env, tab: i32) { kit_core::selected(tab as usize) }
    Java_dev_kit_Kit_open(env, path: JByteArray<'a>) {
        kit_core::open(&read(env.convert_byte_array(&path)?))
    }
    Java_dev_kit_Kit_resized(_env, width: f32) { kit_core::resized(width) }
    Java_dev_kit_Kit_fetched(env, id: i32, status: i32, body: JByteArray<'a>) {
        let body = read(env.convert_byte_array(&body)?);
        let result = match status {
            0 => Err(body),
            status => Ok(Response { status: status as u16, body }),
        };
        kit_core::fetched(id as usize, result)
    }
    Java_dev_kit_Kit_answered(_env, alert: i32, button: i32) {
        kit_core::answered(alert as usize, button as usize)
    }
}

fn read(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).into_owned()
}
