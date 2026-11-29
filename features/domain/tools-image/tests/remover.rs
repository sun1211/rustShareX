//! Tests of the background remover service over memory seams.
//!
//! Ported from: `$TS packages/core/test/services/background-remover-service.test.ts`.

use std::cell::{Cell, RefCell};
use sx_feature_tools_image::remover::{
    ModelEntry, ModelFile, RemoveOutcome, RemoveProcess, RemoverFiles, RemoverOptions, RemoverService,
    RemoverStore,
};
use sx_tools_data::analyze_image::Clock;

/// Memory files: a Models folder, a picture, and the files written.
struct Files {
    /// `None` in sandbox mode.
    folder: Option<String>,
    /// Entries of the Models folder.
    models: Vec<ModelFile>,
    /// Files that can be read.
    readable: Vec<String>,
    /// Files written.
    written: RefCell<Vec<(String, Vec<u8>)>>,
}

impl RemoverFiles for Files {
    fn models_folder(&self) -> Option<String> {
        self.folder.clone()
    }
    fn list_models(&self) -> Vec<ModelFile> {
        self.models.clone()
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        // Only known pictures can be read
        if self.readable.iter().any(|p| p == path) {
            Ok(vec![1, 2, 3])
        } else {
            Err("not found".to_owned())
        }
    }
    fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.written.borrow_mut().push((path.to_owned(), bytes.to_vec()));
        Ok(())
    }
}

/// A process that records its calls and may fail.
struct Process {
    /// Recorded calls.
    calls: RefCell<Vec<String>>,
    /// The clock the process advances.
    clock: Cell<i64>,
    /// Whether the model rejects the picture.
    fails: bool,
}

impl Clock for Process {
    fn now(&self) -> i64 {
        self.clock.get()
    }
}

impl RemoveProcess for Process {
    fn process(&self, image: &[u8], model_path: &str, device: &str) -> Result<(Vec<u8>, String), String> {
        self.calls
            .borrow_mut()
            .push(format!("process {model_path} {device} {}", image.len()));
        self.clock.set(self.clock.get() + 250);
        // The model may reject the picture
        if self.fails {
            Err("Model rejected the picture".to_owned())
        } else {
            Ok((vec![9], "CPU".to_owned()))
        }
    }
}

/// The saved options.
struct Store(RefCell<RemoverOptions>);

impl RemoverStore for Store {
    fn get(&self) -> RemoverOptions {
        self.0.borrow().clone()
    }
    fn set(&self, options: RemoverOptions) {
        *self.0.borrow_mut() = options;
    }
}

/// One memory setup.
struct Setup {
    files: Files,
    process: Process,
    store: Store,
}

/// A setup with the given models and saved selection.
fn setup(models: &[&str], selected: &str, fails: bool, sandbox: bool) -> Setup {
    Setup {
        files: Files {
            // Sandbox mode has no folder
            folder: if sandbox { None } else { Some("/m".to_owned()) },
            models: models
                .iter()
                .map(|n| ModelFile {
                    name: (*n).to_owned(),
                    size: 2048,
                    is_dir: false,
                })
                .chain([ModelFile {
                    name: "notes.txt".to_owned(),
                    size: 1,
                    is_dir: false,
                }])
                .chain([ModelFile {
                    name: "sub.onnx".to_owned(),
                    size: 0,
                    is_dir: true,
                }])
                .collect(),
            readable: vec!["/p/pic.jpg".to_owned()],
            written: RefCell::new(Vec::new()),
        },
        process: Process {
            calls: RefCell::new(Vec::new()),
            clock: Cell::new(1000),
            fails,
        },
        store: Store(RefCell::new(RemoverOptions {
            selected_model_file_name: selected.to_owned(),
            selected_device: "Auto".to_owned(),
        })),
    }
}

/// The service over a setup.
fn service(s: &Setup) -> RemoverService<'_> {
    RemoverService::new(&s.files, &s.process, &s.store, &s.process)
}

/// Covers: [F-T-17] [FS-15-09] [S-TOOL-09]
#[test]
fn lists_only_the_onnx_files_sorted_with_sizes_and_selects_the_first_when_none_is_saved() {
    // Scenario: two models, a text file and a folder named like a model
    let s = setup(&["b.onnx", "a.onnx"], "", false, false);
    let state = service(&s).state();
    let names: Vec<&str> = state
        .models
        .iter()
        .map(|m: &ModelEntry| m.display_name.as_str())
        .collect();
    // Only .onnx files, sorted, with "name (size)"
    assert_eq!(names, ["a.onnx (2 KB)", "b.onnx (2 KB)"]);
    assert_eq!(state.options.selected_model_file_name, "a.onnx");
    assert!(!state.guide_highlighted);
}

/// Covers: [F-T-17] [FS-15-09] [S-TOOL-09]
#[test]
fn the_saved_model_stays_while_it_exists_and_no_model_highlights_the_guide() {
    // Scenario: saved, vanished, empty folder, sandbox
    let kept = setup(&["b.onnx", "a.onnx"], "b.onnx", false, false);
    assert_eq!(service(&kept).state().options.selected_model_file_name, "b.onnx");
    let gone = setup(&["b.onnx", "a.onnx"], "gone.onnx", false, false);
    assert_eq!(service(&gone).state().options.selected_model_file_name, "a.onnx");
    let empty = service_state(&setup(&[], "", false, false));
    assert_eq!(
        (
            empty.models.len(),
            empty.options.selected_model_file_name.as_str(),
            empty.guide_highlighted
        ),
        (0, "", true)
    );
    let sandbox = service_state(&setup(&["a.onnx"], "", false, true));
    assert_eq!((sandbox.models_folder, sandbox.models.len()), (None, 0));
}

/// The state of a setup.
fn service_state(s: &Setup) -> sx_feature_tools_image::remover::RemoverState {
    service(s).state()
}

/// Covers: [F-T-17] [FS-15-10]
#[test]
fn remove_runs_the_model_and_reports_the_time_and_device_or_a_message() {
    // Scenario: ok, a missing model, a failing model, an unreadable picture
    let s = setup(&["b.onnx", "a.onnx"], "", false, false);
    assert_eq!(
        service(&s).remove("/p/pic.jpg", "a.onnx", "Auto"),
        RemoveOutcome::Done {
            png: vec![9],
            milliseconds: 250,
            execution_device: "CPU".to_owned()
        }
    );
    assert_eq!(*s.process.calls.borrow(), ["process /m/a.onnx Auto 3"]);
    assert_eq!(
        service(&s).remove("/p/pic.jpg", "zzz.onnx", "CPU"),
        RemoveOutcome::Failed {
            message: "Select a background removal model first.".to_owned()
        }
    );
    let failing = setup(&["a.onnx"], "", true, false);
    assert_eq!(
        service(&failing).remove("/p/pic.jpg", "a.onnx", "GPU"),
        RemoveOutcome::Failed {
            message: "Model rejected the picture".to_owned()
        }
    );
    // The picture cannot be read: a failure, the model is not run
    assert!(matches!(
        service(&failing).remove("/p/nope.jpg", "a.onnx", "CPU"),
        RemoveOutcome::Failed { .. }
    ));
    assert_eq!(failing.process.calls.borrow().len(), 1);
}

/// Covers: [F-T-17] [FS-15-10]
#[test]
fn save_overwrites_a_png_source_other_sources_need_save_as() {
    // Scenario: png, jpg, webp, none
    let s = setup(&[], "", false, false);
    let svc = service(&s);
    let t = svc.save_target(Some("/p/a.png"));
    assert_eq!(
        (t.path.as_deref(), t.suggested_name.as_str()),
        (Some("/p/a.png"), "a-output.png")
    );
    let t = svc.save_target(Some("/p/b.JPG"));
    assert_eq!((t.path, t.suggested_name.as_str()), (None, "b-output.png"));
    let t = svc.save_target(Some("/p/c.webp"));
    assert_eq!((t.path, t.suggested_name.as_str()), (None, "c-output.png"));
    let t = svc.save_target(None);
    assert_eq!((t.path, t.suggested_name.as_str()), (None, "image-output.png"));
    // Save writes the bytes; the options are stored
    svc.save(&[5, 6], "/out/x.png").expect("written");
    assert_eq!(*s.files.written.borrow(), [("/out/x.png".to_owned(), vec![5, 6])]);
    svc.set_options(RemoverOptions {
        selected_model_file_name: "b.onnx".to_owned(),
        selected_device: "CPU".to_owned(),
    });
    assert_eq!(s.store.get().selected_device, "CPU");
}
