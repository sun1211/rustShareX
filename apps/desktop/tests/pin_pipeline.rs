//! A capture runs the real tasks pipeline with the desktop's pin hook, and the picture lands in the pin hub.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sharex_desktop::image_host::PinHooks;
use std::sync::Arc;
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_feature_pin::PinHub;
use sx_feature_tasks::Tasks;
use sx_feature_tasks::pipeline::PipelineSettings;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fake::{FakeClock, MemoryFileSystem, RecordingPrinter};
use sx_raster::RgbaImage;

/// Runs one captured picture through the pipeline with `flags`; returns the hub and the printer that was given.
fn capture(flags: AfterCaptureTasks, width: u32, height: u32) -> (PinHub, RecordingPrinter) {
    // Step of the scenario, checked against the real app
    let mut p = fake_platform();
    p.fs = Arc::new(MemoryFileSystem::new());
    let printer = RecordingPrinter::new();
    let tasks = Tasks::new(&p, Arc::new(FakeClock::new(1_700_000_000_000, 0)));
    let hub = PinHub::new();
    tasks
        .register_pipeline(Arc::new(PinHooks::new(
            hub.clone(),
            sharex_desktop::effects_host::EffectPresets::default(),
            Arc::new(printer.clone()),
        )))
        .unwrap();
    let pipe = tasks.pipeline();
    // The task saves into a fake folder with a fixed name, so the test can find the file it made
    pipe.configure(PipelineSettings {
        after_capture: flags.bits(),
        save_dir: "/shots".to_owned(),
        recovery_dir: "/recovery".to_owned(),
        name_pattern: "shot".to_owned(),
        ..PipelineSettings::default()
    });
    let mut k = TestKernel::with(KernelBuilder::new().add(tasks))
        .platform(p)
        .start()
        .unwrap();
    pipe.put_image(
        TaskId(1),
        RgbaImage::new(width, height, vec![200; (width * height * 4) as usize]).unwrap(),
    );
    k.dispatch_as(
        Origin::Control,
        "tasks.start_image",
        json!({ "task": 1, "blob": 0 }),
    )
    .unwrap();
    k.settle().unwrap();
    (hub, printer)
}

/// Covers: [F-PIPE-10] the PinToScreen after-capture step pins the captured picture
#[test]
fn pin_to_screen_flag_pins_the_captured_picture() {
    let (hub, _) = capture(AfterCaptureTasks::PIN_TO_SCREEN, 30, 20);
    assert_eq!(hub.count(), 1);
    let entry = hub.entries().pop().unwrap();
    assert_eq!((entry.picture.width(), entry.picture.height()), (30, 20));
}

/// Covers: [F-PIPE-10] without the flag nothing is pinned
#[test]
fn without_the_flag_nothing_is_pinned() {
    assert_eq!(capture(AfterCaptureTasks::empty(), 30, 20).0.count(), 0);
}

/// Covers: [F-PIPE-10] SendImageToPrinter sends the captured picture to the platform printer, fitted, one copy
#[test]
fn send_image_to_printer_prints_the_captured_picture() {
    let (_, printer) = capture(AfterCaptureTasks::SEND_IMAGE_TO_PRINTER, 30, 20);
    let jobs = printer.jobs();
    // One job with the picture's size; wider than tall prints landscape
    assert_eq!(jobs.len(), 1);
    assert_eq!((jobs[0].0, jobs[0].1), (30, 20));
    assert_eq!(
        (jobs[0].2.copies, jobs[0].2.landscape, jobs[0].2.fit_to_page),
        (1, true, true)
    );
    assert_eq!(jobs[0].2.printer, None);
    // A tall picture prints portrait
    let (_, tall) = capture(AfterCaptureTasks::SEND_IMAGE_TO_PRINTER, 20, 30);
    assert!(!tall.jobs()[0].2.landscape);
}

/// Covers: [F-PIPE-10] without the flag nothing is printed
#[test]
fn without_the_flag_nothing_is_printed() {
    assert!(capture(AfterCaptureTasks::empty(), 30, 20).1.jobs().is_empty());
}
