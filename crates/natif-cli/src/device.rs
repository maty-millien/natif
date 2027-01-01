use crate::{Result, android, ios};

pub struct Device {
    pub name: String,
    pub id: String,
    pub is_phone: bool,
    pub is_ready: bool,
}

pub fn list() -> Result {
    for (system, devices) in [("ios", ios::devices()), ("android", android::devices())] {
        match devices {
            Ok(devices) => devices.iter().for_each(|device| {
                let kind = if device.is_phone {
                    "phone"
                } else {
                    "simulator"
                };
                println!("{system:8} {kind:10} {:28} {}", device.name, device.id);
            }),
            Err(error) => println!("{system:8} {error}"),
        }
    }
    Ok(())
}

pub fn find(devices: Vec<Device>, wanted: &str) -> Result<Device> {
    devices
        .into_iter()
        .find(|device| device.name == wanted || device.id == wanted)
        .ok_or_else(|| {
            format!("no device is named {wanted}. `cargo run devices` lists them").into()
        })
}
