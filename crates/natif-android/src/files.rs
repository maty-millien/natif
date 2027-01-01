macro_rules! kotlin {
    ($($name:literal)*) => {
        &[$((
            concat!("kotlin/", $name, ".kt"),
            include_str!(concat!("../kotlin/", $name, ".kt")),
        )),*]
    };
}

pub const FILES: &[(&str, &str)] = kotlin! {
    "Controls"
    "Dates"
    "Device"
    "Fields"
    "Files"
    "Icons"
    "Languages"
    "Layouts"
    "Lists"
    "Main"
    "Motion"
    "Natif"
    "Native"
    "Network"
    "Node"
    "Notices"
    "Panel"
    "Storage"
    "Touch"
    "Views"
};
pub const DRAWING: &str = include_str!("../kotlin/Drawing.kt");
pub const LIVE: &str = include_str!("../kotlin/Live.kt");
pub const PUSH: &str = include_str!("../kotlin/Push.kt");
