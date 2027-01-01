use natif::*;

const PROMO: Color = Color::hex(0x7C3AED).dark(0xA78BFA);

fn app() -> impl View {
    let mode = saved("mode", Mode::System);
    let modes = [
        (Mode::System, "Like the device"),
        (Mode::Light, "Light"),
        (Mode::Dark, "Dark"),
    ];
    screen("Settings")
        .content((text("Appearance").color(PROMO), select(mode, modes)))
        .theme(Theme::accent(Color::hex(0xC2410C).dark(0xFB923C)))
        .mode(mode)
}
