#![cfg(target_os = "android")]

#[cfg(feature = "live")]
mod live;

use std::ffi::{CString, c_char, c_int};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use jni::objects::{Global, JByteArray, JClass, JObject};
use jni::{Env, EnvUnowned, JavaVM, errors::Error, errors::ThrowRuntimeExAndDefault};
use jni::{jni_sig, jni_str};
use natif_core::{
    Device, DeviceKind, Edges, Format, Host, Id, Level, Locale, Network, Op, Response, Store,
    System, Touch, View, Window, Work,
};
use serde_json::{Value, json};

unsafe extern "C" {
    safe fn natif_main();
}

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

#[derive(Clone)]
struct Android(JavaVM, Arc<Global<JClass<'static>>>);

impl Android {
    fn with<T>(&self, action: impl FnOnce(&mut Env) -> Result<T, Error>) -> T {
        self.0.attach_current_thread(action).unwrap()
    }

    fn ask(&self, language: &str, question: &str) -> String {
        self.with(|env| {
            let language = env.byte_array_from_slice(language.as_bytes())?;
            let question = env.byte_array_from_slice(question.as_bytes())?;
            let text = env
                .call_static_method(
                    &*self.1,
                    jni_str!("format"),
                    jni_sig!("([B[B)[B"),
                    &[(&language).into(), (&question).into()],
                )?
                .l()?;
            let text = env.cast_local::<JByteArray>(text)?;
            read(env, &text)
        })
    }

    fn write(&self, level: Level, text: &str) {
        let priority = match level {
            Level::Info => 4,
            Level::Warning => 5,
            Level::Error | Level::Panic => 6,
        };
        let line = CString::new(text.replace('\0', "")).unwrap();
        unsafe { __android_log_write(priority, c"natif".as_ptr(), line.as_ptr()) };
        if level == Level::Panic {
            let _ = self.0.attach_current_thread(|env| {
                let text = env.byte_array_from_slice(text.as_bytes())?;
                let arguments = [(&text).into()];
                env.call_static_method(&*self.1, jni_str!("stop"), jni_sig!("([B)V"), &arguments)?;
                Ok::<_, Error>(())
            });
        }
    }
}

impl Host for Android {
    fn apply(&self, ops: Vec<Op>) {
        let batch = Value::from_iter(ops.into_iter().map(encode)).to_string();
        self.with(|env| {
            let batch = env.byte_array_from_slice(batch.as_bytes())?;
            env.call_static_method(
                &*self.1,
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
                    jni_str!("dev/natif/Storage"),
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
                jni_str!("dev/natif/Storage"),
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

    fn waker(&self) -> Arc<dyn Fn(Id) + Send + Sync> {
        let android = self.clone();
        Arc::new(move |id| {
            android.with(|env| {
                let id = (id as i32).into();
                env.call_static_method(&*android.1, jni_str!("wake"), jni_sig!("(I)V"), &[id])?;
                Ok(())
            })
        })
    }

    fn device(&self) -> Device {
        let text = self.with(|env| {
            let text = env
                .call_static_method(&*self.1, jni_str!("device"), jni_sig!("()[B"), &[])?
                .l()?;
            let text = env.cast_local::<JByteArray>(text)?;
            read(env, &text)
        });
        let about: Value = serde_json::from_str(&text).unwrap();
        let text = |name: &str| about[name].as_str().unwrap_or_default().to_string();
        Device {
            system: System::Android,
            system_version: text("system_version"),
            kind: match about["kind"].as_str() {
                Some("Computer") => DeviceKind::Computer,
                Some("Tablet") => DeviceKind::Tablet,
                _ => DeviceKind::Phone,
            },
            model: text("model"),
            memory: about["memory"].as_u64(),
            id: text("id"),
            app_version: text("app_version"),
            app_build: text("app_build"),
        }
    }

    fn locale(&self) -> Locale {
        locale(&self.ask("", "\"Locale\""))
    }

    fn format(&self, language: &str, value: Format) -> String {
        self.ask(language, &serde_json::to_string(&value).unwrap())
    }

    fn now(&self) -> u64 {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        now.unwrap_or_default().as_millis() as u64
    }
}

fn locale(text: &str) -> Locale {
    let (region, wanted): (String, Vec<String>) = serde_json::from_str(text).unwrap();
    Locale {
        language: wanted[0].clone(),
        region,
        wanted,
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
    let machine = JavaVM::singleton().unwrap();
    #[cfg(feature = "live")]
    if natif_core::is_running() {
        return live::swap(&machine, || natif_core::restart(app));
    }
    let class = machine.attach_current_thread(|env| {
        let class = env.find_class(jni_str!("dev/natif/Natif"))?;
        env.new_global_ref(class)
    });
    let android = Android(machine, Arc::new(class.unwrap()));
    let reporter = android.clone();
    natif_core::report(move |level, text| reporter.write(level, text));
    natif_core::start(android, app);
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
    Java_dev_natif_Natif_start(_env) { natif_main() }
    Java_dev_natif_Natif_tap(_env, id: i32) { natif_core::tap(id as usize) }
    Java_dev_natif_Natif_doubleTapped(_env, id: i32) { natif_core::double_tapped(id as usize) }
    Java_dev_natif_Natif_longPressed(_env, id: i32) { natif_core::long_pressed(id as usize) }
    Java_dev_natif_Natif_touched(_env, id: i32, kind: i32, on: bool) {
        let kind = match kind {
            0 => Touch::Pressed,
            1 => Touch::Hovered,
            _ => Touch::Focused,
        };
        natif_core::touched(id as usize, kind, on)
    }
    Java_dev_natif_Natif_dark(_env, on: bool) { natif_core::dark(on) }
    Java_dev_natif_Natif_input(env, id: i32, text: JByteArray<'a>) {
        natif_core::input(id as usize, read(env, &text)?)
    }
    Java_dev_natif_Natif_submitted(_env, id: i32) { natif_core::submitted(id as usize) }
    Java_dev_natif_Natif_focused(_env, id: i32, on: bool) { natif_core::focused(id as usize, on) }
    Java_dev_natif_Natif_pulled(_env, id: i32) { natif_core::pulled(id as usize) }
    Java_dev_natif_Natif_swiped(_env, row: i32, index: i32) {
        natif_core::swiped(row as usize, index as usize)
    }
    Java_dev_natif_Natif_toggled(_env, id: i32, on: bool) { natif_core::toggled(id as usize, on) }
    Java_dev_natif_Natif_chosen(_env, id: i32, index: i32) {
        natif_core::chosen(id as usize, index as usize)
    }
    Java_dev_natif_Natif_slid(_env, id: i32, value: f64) { natif_core::slid(id as usize, value) }
    Java_dev_natif_Natif_replied(env, id: i32, ok: bool, text: JByteArray<'a>) {
        let text = read(env, &text)?;
        natif_core::replied(id as usize, if ok { Ok(text) } else { Err(text) })
    }
    Java_dev_natif_Natif_happened(env, id: i32, ok: bool, text: JByteArray<'a>) {
        let text = read(env, &text)?;
        natif_core::happened(id as usize, if ok { Ok(text) } else { Err(text) })
    }
    Java_dev_natif_Natif_woken(_env, id: i32) { natif_core::woken(id as usize) }
    Java_dev_natif_Natif_work(env, work: JByteArray<'a>) -> JByteArray<'a> {
        let work: Work = serde_json::from_str(&read(env, &work)?).unwrap();
        env.byte_array_from_slice(work.run().as_bytes())?
    }
    Java_dev_natif_Natif_row(_env, list: i32, index: i32) -> i32 {
        natif_core::row(list as usize, index as usize) as i32
    }
    Java_dev_natif_Natif_freeRow(_env, row: i32) { natif_core::free_row(row as usize) }
    Java_dev_natif_Natif_popped(_env) { natif_core::popped() }
    Java_dev_natif_Natif_panelClosed(_env) { natif_core::panel_closed() }
    Java_dev_natif_Natif_leaving(_env) { natif_core::leaving() }
    Java_dev_natif_Natif_selected(_env, tab: i32) { natif_core::selected(tab as usize) }
    Java_dev_natif_Natif_open(env, path: JByteArray<'a>) {
        natif_core::open(&read(env, &path)?)
    }
    Java_dev_natif_Natif_resized(
        _env,
        width: f32,
        height: f32,
        top: f32,
        end: f32,
        bottom: f32,
        start: f32,
        density: f32
    ) {
        let safe = Edges { top, end, bottom, start };
        natif_core::resized(Window { width, height, safe, density })
    }
    Java_dev_natif_Natif_network(_env, kind: i32) {
        natif_core::network(match kind {
            0 => Network::Wifi,
            1 => Network::Mobile,
            2 => Network::Other,
            _ => Network::Offline,
        })
    }
    Java_dev_natif_Natif_active(_env, on: bool) { natif_core::active(on) }
    Java_dev_natif_Natif_located(env, text: JByteArray<'a>) {
        natif_core::located(locale(&read(env, &text)?))
    }
    Java_dev_natif_Natif_fetched(env, id: i32, status: i32, headers: JByteArray<'a>, body: JByteArray<'a>) {
        let result = match status {
            0 => Err(read(env, &body)?),
            status => Ok(Response {
                status: status as u16,
                headers: serde_json::from_str(&read(env, &headers)?).unwrap(),
                body: env.convert_byte_array(&body)?,
            }),
        };
        natif_core::fetched(id as usize, result)
    }
    Java_dev_natif_Natif_answered(_env, alert: i32, button: i32) {
        natif_core::answered(alert as usize, button as usize)
    }
}

fn read(env: &Env, bytes: &JByteArray) -> Result<String, Error> {
    Ok(String::from_utf8_lossy(&env.convert_byte_array(bytes)?).into_owned())
}
