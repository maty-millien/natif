fn main() {
    #[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
    kit_cli::kit()
}
