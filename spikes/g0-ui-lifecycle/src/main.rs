//! Spike G0 (plan v6 card B0): can the UI stack really leave the process?
//!
//! One tray app, five variants selected by `--variant`:
//! - `own-loop` (V1): winit + egui-winit + egui-wgpu, everything dropped at Down;
//! - `eframe-return` (V2): `eframe::run_native` once per Up, the tray outside it;
//! - `device-kept` (V3): V1 but the wgpu instance, adapter, device and queue are kept;
//! - `eframe-hide` (V4): today's design, one hidden eframe window, the control;
//! - `leak` (V0): V1 with the `Painter` never dropped, the control that proves the measurement sees a leak.
//!
//! Each runs the scenario of the card on this Mac and writes the same JSON as `cargo xtask resource`.

mod content;
mod eframe_variants;
mod os;
mod own;
mod probe;
mod report;
mod scenario;
mod shell;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use probe::Probe;
use scenario::{Host, Plan};

/// What the command line asked for.
struct Args {
    variant: String,
    out: PathBuf,
    plan: Plan,
}

/// Parses `--variant`, `--out`, `--cycles` and the shortening options used for dry runs.
fn parse(raw: &[String]) -> Result<Args, String> {
    let mut variant = None;
    let mut out = None;
    let mut plan = Plan::default();
    let mut iter = raw.iter();
    // Every option takes one value
    while let Some(name) = iter.next() {
        let value = iter.next().ok_or_else(|| format!("{name} needs a value"))?;
        let number = |text: &str| {
            text.parse::<f64>()
                .map_err(|_| format!("{name}: `{text}` is not a number"))
        };
        // The options of the card, then the shortening ones
        match name.as_str() {
            "--variant" => variant = Some(value.clone()),
            "--out" => out = Some(PathBuf::from(value)),
            "--cycles" => {
                plan.cycles = value
                    .parse()
                    .map_err(|_| format!("--cycles: `{value}` is not a number"))?
            }
            "--s0-secs" => plan.s0_secs = number(value)?,
            "--up-secs" => plan.up_secs = number(value)?,
            "--down-secs" => plan.down_secs = number(value)?,
            "--settle" => {
                let parts: Result<Vec<f64>, String> = value.split(',').map(number).collect();
                let parts = parts?;
                // Exactly the three moments the card names
                plan.settle_secs = <[f64; 3]>::try_from(parts)
                    .map_err(|_| "--settle needs three comma-separated seconds".to_owned())?;
            }
            // Anything else is a typo the user should hear about
            other => return Err(format!("unknown option {other}")),
        }
    }
    let variant =
        variant.ok_or("--variant is required (own-loop, eframe-return, device-kept, eframe-hide, leak)")?;
    let out = out.ok_or("--out is required")?;
    Ok(Args { variant, out, plan })
}

fn main() {
    // The clock of "start to tray ready" starts here
    let start = Instant::now();
    let raw: Vec<String> = std::env::args().skip(1).collect();
    // Parse the command line before anything is started
    let args = match parse(&raw) {
        Ok(args) => args,
        // A bad command line is the only failure that stops before any measuring
        Err(message) => {
            eprintln!("g0-ui-lifecycle: {message}");
            std::process::exit(2);
        }
    };
    let probe = Arc::new(Probe::new(start));
    let variant = args.variant.clone();
    let out_path = args.out.clone();
    let plan = args.plan.clone();
    let driver_probe = Arc::clone(&probe);
    // The driver runs the scenario, writes the JSON and ends the process
    let drive = move |host: Arc<dyn Host>| {
        let outcome = scenario::run(&*host, &driver_probe, &plan, start);
        let notes = driver_probe.notes();
        // The JSON is the product; a failure to write it is the loudest thing the run can say
        if let Err(error) = report::write(&out_path, &variant, &outcome, &notes) {
            eprintln!("g0-ui-lifecycle: cannot write {}: {error}", out_path.display());
            std::process::exit(1);
        }
        println!("g0-ui-lifecycle: wrote {}", out_path.display());
        std::process::exit(0);
    };
    // The main thread owns the event loop of the variant
    let result = match args.variant.as_str() {
        "own-loop" => own::run(own::Mode::Full, probe, drive),
        "device-kept" => own::run(own::Mode::DeviceKept, probe, drive),
        "leak" => own::run(own::Mode::Leak, probe, drive),
        "eframe-return" => eframe_variants::run_return(probe, drive),
        "eframe-hide" => eframe_variants::run_hide(probe, drive),
        other => Err(format!("unknown variant `{other}`")),
    };
    // The loop ends only on an error: the driver exits the process itself when it is done
    if let Err(error) = result {
        eprintln!("g0-ui-lifecycle: {error}");
        std::process::exit(1);
    }
}
