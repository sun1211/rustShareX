//! `sharex-cli`: the headless command line over the catalog (architect §6.4). All logic is in the library.

use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let env = |key: &str| std::env::var(key).ok();
    let code = sharex_cli::run(&args, &env, &mut out, &mut err);
    // A closed pipe must not turn into a panic: ignore write failures on the way out.
    let _ = std::io::stdout().write_all(&out);
    let _ = std::io::stderr().write_all(&err);
    std::process::exit(code);
}
