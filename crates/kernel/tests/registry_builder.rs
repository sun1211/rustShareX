//! R1-03 acceptance: registry duplicate detection, builder validation, JSON params decoding.

use serde::{Deserialize, Serialize};
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_kernel::{
    BuildError, Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer,
    KernelBuilder, ReadView, Registry,
};

#[derive(Deserialize, Serialize)]
struct AddParams {
    a: i64,
    b: i64,
}

struct Add;
impl Command for Add {
    const ID: &'static str = "math.add";
    type Params = AddParams;
    type Output = i64;
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.math.add")
    }
    fn run(_ctx: &mut Ctx, p: AddParams) -> Result<i64, CommandError> {
        Ok(p.a + p.b)
    }
}

struct Undo;
impl Command for Undo {
    const ID: &'static str = "edit.undo";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            default_shortcut: Some("Ctrl+Z"),
            ..CommandMeta::new("cmd.edit.undo")
        }
    }
    fn run(_ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        Ok(())
    }
}

struct Redo;
impl Command for Redo {
    const ID: &'static str = "edit.redo";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            default_shortcut: Some("Ctrl+Z"),
            ..CommandMeta::new("cmd.edit.redo")
        }
    }
    fn run(_ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        Ok(())
    }
}

struct Follow;
impl Command for Follow {
    const ID: &'static str = "math.follow";
    type Params = ();
    type Output = usize;
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.math.follow")
    }
    fn enabled(_view: &ReadView, _p: &()) -> Result<(), sx_contracts::message::Message> {
        Err(sx_kernel::message::message("reason.noDocument"))
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<usize, CommandError> {
        ctx.enqueue(sx_kernel::CommandRequest {
            id: "math.add".into(),
            params: serde_json::json!({"a": 1, "b": 2}),
        });
        Ok(ctx.queued().len())
    }
}

struct Simple {
    id: &'static str,
    kind: FeatureKind,
    requires: &'static [&'static str],
}
impl Feature for Simple {
    fn id(&self) -> &'static str {
        self.id
    }
    fn kind(&self) -> FeatureKind {
        self.kind
    }
    fn requires(&self) -> &'static [&'static str] {
        self.requires
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // Only the feature called "math" registers anything.
        if self.id == "math" {
            ins.command::<Add>()?;
            ins.command::<Follow>()?;
            ins.job_handler(JobHandler {
                job: JobKind::PrintScreen,
                command: "math.add",
            })?;
        }
        Ok(())
    }
}

fn core(id: &'static str, requires: &'static [&'static str]) -> Simple {
    Simple {
        id,
        kind: FeatureKind::Core,
        requires,
    }
}
fn domain(id: &'static str, requires: &'static [&'static str]) -> Simple {
    Simple {
        id,
        kind: FeatureKind::Domain,
        requires,
    }
}

#[test]
fn registry_duplicate_command_id_fails() {
    let mut registry = Registry::new();
    registry.register::<Add>("a").unwrap();
    let err = registry.register::<Add>("b").unwrap_err();
    assert_eq!(
        err,
        InstallError::DuplicateCommand {
            id: "math.add".into(),
            first: "a".into(),
            second: "b".into()
        }
    );
}

#[test]
fn registry_duplicate_shortcut_fails_and_leaves_no_trace() {
    let mut registry = Registry::new();
    registry.register::<Undo>("edit").unwrap();
    let err = registry.register::<Redo>("edit").unwrap_err();
    assert!(matches!(err, InstallError::DuplicateShortcut { ref shortcut, .. } if shortcut == "Ctrl+Z"));
    // The failed command must not be registered.
    assert!(registry.get("edit.redo").is_none());
    assert_eq!(registry.len(), 1);
}

#[test]
fn registry_duplicate_job_handler_fails() {
    let mut registry = Registry::new();
    registry
        .register_job_handler(JobHandler {
            job: JobKind::PrintScreen,
            command: "a",
        })
        .unwrap();
    let err = registry
        .register_job_handler(JobHandler {
            job: JobKind::PrintScreen,
            command: "b",
        })
        .unwrap_err();
    assert!(matches!(err, InstallError::DuplicateJobHandler { ref job, .. } if job == "PrintScreen"));
}

#[test]
fn registry_handler_for_unknown_command_fails_validation() {
    let mut registry = Registry::new();
    registry
        .register_job_handler(JobHandler {
            job: JobKind::ActiveWindow,
            command: "nope",
        })
        .unwrap();
    assert!(matches!(
        registry.validate_handlers(),
        Err(InstallError::UnknownHandlerCommand { .. })
    ));
}

#[test]
fn registry_json_params_decode_errors_are_invalid_params() {
    let mut registry = Registry::new();
    registry.register::<Add>("math").unwrap();
    let mut ctx = Ctx::new(Origin::Control, None);
    // Wrong field type.
    let err = registry
        .run_raw("math.add", &mut ctx, serde_json::json!({"a": "x", "b": 2}))
        .unwrap_err();
    assert!(matches!(err, CommandError::InvalidParams(_)));
    // Missing field.
    assert!(matches!(
        registry.run_raw("math.add", &mut ctx, serde_json::json!({"a": 1})),
        Err(CommandError::InvalidParams(_))
    ));
    // Valid params run and encode the output.
    assert_eq!(
        registry
            .run_raw("math.add", &mut ctx, serde_json::json!({"a": 2, "b": 3}))
            .unwrap(),
        serde_json::json!(5)
    );
    // Unknown id.
    assert_eq!(
        registry.run_raw("nope", &mut ctx, serde_json::Value::Null),
        Err(CommandError::Unknown("nope".into()))
    );
}

#[test]
fn registry_listing_filters_by_id_and_label_case_insensitively() {
    let mut registry = Registry::new();
    registry.register::<Add>("math").unwrap();
    registry.register::<Undo>("edit").unwrap();
    assert_eq!(registry.commands(None).len(), 2);
    assert_eq!(registry.commands(Some("MATH")).len(), 1);
    // The label key is searched too.
    assert_eq!(registry.commands(Some("cmd.edit")).len(), 1);
    assert!(registry.commands(Some("zzz")).is_empty());
    assert_eq!(registry.commands(None)[0].feature, "edit");
}

#[test]
fn registry_enabled_reports_the_reason_and_context_queues_follow_ups() {
    let mut registry = Registry::new();
    // Register a command whose precondition always fails and which queues a follow-up.
    registry.register::<Follow>("math").unwrap();
    let reason = registry
        .enabled("math.follow", &ReadView::default(), &serde_json::Value::Null)
        .unwrap_err();
    assert!(matches!(reason, CommandError::Disabled(m) if m.key == "reason.noDocument"));
    let mut ctx = Ctx::new(Origin::Ui, None);
    registry
        .run_raw("math.follow", &mut ctx, serde_json::Value::Null)
        .unwrap();
    assert_eq!(ctx.take_queued().len(), 1);
    assert!(ctx.queued().is_empty());
}

#[test]
fn builder_installs_in_declared_order_and_registers_commands() {
    let kernel = KernelBuilder::new()
        .add(core("settings", &[]))
        .add(domain("math", &["settings"]))
        .build()
        .unwrap();
    assert_eq!(kernel.order, vec!["settings", "math"]);
    assert_eq!(
        kernel.registry.handler_for(JobKind::PrintScreen),
        Some("math.add")
    );
    assert!(kernel.registry.get("math.add").is_some());
}

#[test]
fn builder_missing_dependency_fails() {
    let err = KernelBuilder::new()
        .add(domain("capture", &["settings"]))
        .build()
        .err()
        .unwrap();
    assert_eq!(
        err,
        BuildError::MissingDependency {
            feature: "capture".into(),
            requires: "settings".into()
        }
    );
}

#[test]
fn builder_cycle_fails_with_the_path() {
    let err = KernelBuilder::new()
        .add(core("a", &["b"]))
        .add(core("b", &["c"]))
        .add(core("c", &["a"]))
        .build()
        .err()
        .unwrap();
    assert_eq!(
        err,
        BuildError::Cycle(vec!["a".into(), "b".into(), "c".into(), "a".into()])
    );
}

#[test]
fn builder_duplicate_feature_requires_domain_and_order_fail() {
    // Three separate validation failures, one per rule.
    let dup = KernelBuilder::new()
        .add(core("a", &[]))
        .add(core("a", &[]))
        .build()
        .err()
        .unwrap();
    assert_eq!(dup, BuildError::DuplicateFeature("a".into()));
    let to_domain = KernelBuilder::new()
        .add(domain("d", &[]))
        .add(core("c", &["d"]))
        .build()
        .err()
        .unwrap();
    assert!(matches!(to_domain, BuildError::RequiresDomain { .. }));
    let late = KernelBuilder::new()
        .add(core("a", &["b"]))
        .add(core("b", &[]))
        .build()
        .err()
        .unwrap();
    assert!(matches!(late, BuildError::RequiresLater { .. }));
}

#[test]
fn builder_core_after_domain_fails() {
    let err = KernelBuilder::new()
        .add(domain("capture", &[]))
        .add(core("settings", &[]))
        .build()
        .err()
        .unwrap();
    assert_eq!(
        err,
        BuildError::CoreAfterDomain {
            core: "settings".into(),
            domain: "capture".into()
        }
    );
}

#[test]
fn builder_install_failure_names_the_feature() {
    struct Dup;
    impl Feature for Dup {
        fn id(&self) -> &'static str {
            "dup"
        }
        fn kind(&self) -> FeatureKind {
            FeatureKind::Domain
        }
        fn requires(&self) -> &'static [&'static str] {
            &[]
        }
        fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
            ins.command::<Add>()?;
            ins.command::<Add>()
        }
    }
    // The feature registers the same command twice, so its own install fails.
    let err = KernelBuilder::new().add(Dup).build().err().unwrap();
    assert!(matches!(err, BuildError::Install { ref feature, .. } if feature == "dup"));
}
