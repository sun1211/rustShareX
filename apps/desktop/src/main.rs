//! The `sharex-desktop` binary: runs the app and exits with its code.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(sharex_desktop::run(&args));
}
