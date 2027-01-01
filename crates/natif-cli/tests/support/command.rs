use std::{env, io, process, thread};

fn main() {
    if env::var("STOP_WITH_INPUT").is_ok() {
        thread::spawn(|| {
            let _ = io::read_to_string(io::stdin());
            process::exit(0)
        });
    }
    natif_cli::main()
}
