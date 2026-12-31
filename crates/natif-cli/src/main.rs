fn main() {
    #[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
    natif_cli::natif()
}
