//! Commands of the `hotkeys` feature on the test kernel with the fake platform.
//! Ported from: `$TS packages/core/src/services/hotkey-workflow-services.test.ts` (HotkeyService, hotkey notices).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde::Serialize;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_feature_hotkeys::notices::{failed_message, toggled_text};
use sx_feature_hotkeys::{Hotkeys, HotkeysState, RegistrationFailed, Status, Toggled, press_sink};
use sx_hotkeys_model::{HotkeyPlatform, default_hotkeys, to_accelerator};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_platform::fake::{FakeGlobalHotkeys, ScriptedWindowInspector};
use sx_platform::input::{GlobalHotkeys, HotkeyStatus};

/// What the stand-in for the workflows feature saw.
#[derive(Clone, Default, Serialize)]
struct Triggered(Vec<usize>);

/// Stands in for `workflows.trigger`, which lives in another feature.
struct Trigger;

impl Command for Trigger {
    const ID: &'static str = "workflows.trigger";
    type Params = Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.trigger")
    }

    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        // Remember which workflow was asked to run.
        let index = p["index"].as_u64().unwrap_or(u64::MAX) as usize;
        ctx.write::<Triggered, _>(|t| t.0.push(index))?;
        Ok(())
    }
}

/// The stand-in feature; it also records the events of the hotkeys feature.
#[derive(Default)]
struct Stub {
    toggled: Arc<Mutex<Vec<Toggled>>>,
    failed: Arc<Mutex<Vec<RegistrationFailed>>>,
}

impl Feature for Stub {
    fn id(&self) -> &'static str {
        "stub-workflows"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, Triggered::default())?;
        // Record what the notifications feature would show.
        let toggled = Arc::clone(&self.toggled);
        ins.subscribe::<Toggled>(move |e, _v, _r| toggled.lock().unwrap().push(e.clone()));
        let failed = Arc::clone(&self.failed);
        ins.subscribe::<RegistrationFailed>(move |e, _v, _r| failed.lock().unwrap().push(e.clone()));
        ins.command::<Trigger>()
    }
}

struct Rig {
    k: TestKernel,
    os: FakeGlobalHotkeys,
    windows: ScriptedWindowInspector,
    toggled: Arc<Mutex<Vec<Toggled>>>,
    failed: Arc<Mutex<Vec<RegistrationFailed>>>,
}

fn rig(os_kind: HotkeyPlatform) -> Rig {
    let os = FakeGlobalHotkeys::new();
    let windows = ScriptedWindowInspector::new();
    let mut p = fake_platform();
    p.hotkeys = Arc::new(os.clone());
    p.windows = Arc::new(windows.clone());
    let stub = Stub::default();
    let (toggled, failed) = (Arc::clone(&stub.toggled), Arc::clone(&stub.failed));
    let mut k = TestKernel::with(KernelBuilder::new().add(Hotkeys::new(&p, os_kind)).add(stub))
        .platform(p)
        .start()
        .unwrap();
    // Presses reach the kernel the way the composition root wires them.
    let sender = k.dispatcher().runtime().unwrap().sender();
    os.set_sink(press_sink(sender, Arc::new(k.clock().clone())))
        .unwrap();
    Rig {
        k,
        os,
        windows,
        toggled,
        failed,
    }
}

impl Rig {
    fn run(&mut self, origin: Origin, id: &str, params: Value) -> Result<Value, CommandError> {
        let out = self.k.dispatch_as(origin, id, params)?.output;
        self.k.settle().unwrap();
        Ok(out)
    }

    fn update(&mut self, entries: Vec<Value>, show_failed: bool) {
        self.run(
            Origin::Ui,
            "hotkeys.update",
            json!({ "entries": entries, "showFailed": show_failed }),
        )
        .unwrap();
    }

    fn state(&self) -> HotkeysState {
        self.k.view().get::<HotkeysState>().unwrap().clone()
    }

    fn triggered(&self) -> Vec<usize> {
        self.k.view().get::<Triggered>().unwrap().0.clone()
    }

    fn registered(&self, count: usize) -> Vec<bool> {
        (0..count)
            .map(|i| self.os.status(&format!("workflow:{i}")) == HotkeyStatus::Registered)
            .collect()
    }
}

fn entry(index: usize, job: &str, key: &str, ctrl: bool) -> Value {
    json!({ "index": index, "job": job, "description": "", "key": key, "ctrl": ctrl })
}

fn defaults(os: HotkeyPlatform) -> Vec<Value> {
    default_hotkeys(os)
        .iter()
        .enumerate()
        .map(|(i, d)| {
            json!({ "index": i, "job": d.job, "description": "", "key": d.binding.key,
                    "ctrl": d.binding.modifiers.ctrl, "shift": d.binding.modifiers.shift,
                    "alt": d.binding.modifiers.alt, "meta": d.binding.modifiers.meta })
        })
        .collect()
}

/// Covers: [F-HK-03]
/// Ports: R4-13 hotkey-workflow-services#5
#[test]
fn registers_every_configured_workflow_and_unset_ones_are_not_configured() {
    let mut r = rig(HotkeyPlatform::Windows);
    let mut entries = defaults(HotkeyPlatform::Windows);
    // A sixth workflow without a key.
    entries.push(entry(5, "OCR", "", false));
    r.update(entries, true);
    // Five registered, the key-less one not.
    assert_eq!(r.registered(6), [true, true, true, true, true, false]);
    let s = r.state();
    assert_eq!(s.statuses[..5], [Status::Registered; 5]);
    assert_eq!(s.statuses[5], Status::NotConfigured);
}

/// Covers: [F-HK-10][FS-03-09]
/// Ports: R4-13 hotkey-workflow-services#6
#[test]
fn macos_defaults_register_and_never_claim_cmd_shift_3_4_5() {
    let mut r = rig(HotkeyPlatform::Macos);
    r.update(defaults(HotkeyPlatform::Macos), true);
    assert!(r.state().statuses.iter().all(|s| *s == Status::Registered));
    // The defaults are Ctrl+Option+1..5, never Cmd+Shift.
    for d in default_hotkeys(HotkeyPlatform::Macos) {
        assert!(!(d.binding.modifiers.meta && d.binding.modifiers.shift));
        assert!(to_accelerator(&d.binding).is_some());
    }
}

/// Covers: [F-HK-07][FS-03-03]
/// Ports: R4-13 hotkey-workflow-services#7
#[test]
fn press_runs_the_workflow_with_a_repeat_limit() {
    let mut r = rig(HotkeyPlatform::Windows);
    r.update(defaults(HotkeyPlatform::Windows), true);
    // Ctrl+PrtSc is workflow 0.
    assert!(r.os.press("workflow:0"));
    r.k.settle().unwrap();
    r.k.advance(Duration::from_millis(100)).unwrap();
    // A second press 100 ms later is a held key: ignored.
    r.os.press("workflow:0");
    r.k.settle().unwrap();
    assert_eq!(r.triggered(), [0]);
    r.k.advance(Duration::from_millis(500)).unwrap();
    r.os.press("workflow:0");
    r.k.settle().unwrap();
    assert_eq!(r.triggered(), [0, 0]);
}

/// Covers: [F-HK-06][FS-03-03]
/// Ports: R4-13 hotkey-workflow-services#8
#[test]
fn press_is_suppressed_while_a_fullscreen_app_is_active() {
    let mut r = rig(HotkeyPlatform::Windows);
    r.update(defaults(HotkeyPlatform::Windows), true);
    r.run(
        Origin::Ui,
        "hotkeys.settings",
        json!({ "disableOnFullscreen": true }),
    )
    .unwrap();
    r.windows.set_fullscreen(true);
    r.os.press("workflow:1");
    r.k.settle().unwrap();
    assert!(r.triggered().is_empty());
    // Once the fullscreen app is gone the same key works (after the repeat limit).
    r.windows.set_fullscreen(false);
    r.k.advance(Duration::from_millis(600)).unwrap();
    r.os.press("workflow:1");
    r.k.settle().unwrap();
    assert_eq!(r.triggered(), [1]);
}

/// Covers: [F-HK-08][FS-03-05]
/// Ports: R4-13 hotkey-workflow-services#9
#[test]
fn press_is_ignored_while_recording_a_new_hotkey() {
    let mut r = rig(HotkeyPlatform::Windows);
    r.update(defaults(HotkeyPlatform::Windows), true);
    // Recording starts: presses are ignored.
    r.run(Origin::Ui, "hotkeys.set_ignore", json!({ "ignore": true }))
        .unwrap();
    r.os.press("workflow:1");
    r.k.settle().unwrap();
    assert!(r.triggered().is_empty());
    // Recording ends: presses work again.
    r.run(Origin::Ui, "hotkeys.set_ignore", json!({ "ignore": false }))
        .unwrap();
    r.os.press("workflow:1");
    r.k.settle().unwrap();
    assert_eq!(r.triggered(), [1]);
}

/// Covers: [F-HK-04][FS-03-04]
/// Ports: R4-13 hotkey-workflow-services#10
#[test]
fn failed_registration_is_reported_once_and_no_hotkeys_suppresses_it() {
    // Once with the warning on, once with -NoHotkeys.
    for ignore in [false, true] {
        let mut r = rig(HotkeyPlatform::Linux);
        // Another application owns Ctrl+PrintScreen.
        r.os.occupy("Control+PrintScreen");
        r.run(Origin::Ui, "hotkeys.settings", json!({ "ignoreWarning": ignore }))
            .unwrap();
        r.update(defaults(HotkeyPlatform::Linux), true);
        let s = r.state();
        assert_eq!(s.statuses[0], Status::InUse);
        assert_eq!(s.statuses[1], Status::Registered);
        let seen = r.failed.lock().unwrap().clone();
        // -NoHotkeys suppresses the message only; the status stays failed.
        if ignore {
            assert!(seen.is_empty());
        } else {
            assert_eq!(seen.len(), 1);
            assert!(seen[0].text.contains("[Ctrl + PrtSc] RectangleRegion"));
            assert!(!seen[0].text.contains("Snipping Tool"));
        }
    }
}

/// Covers: [F-HK-04][FS-03-10]
/// Ports: R4-13 hotkey-workflow-services#11
#[test]
fn prtsc_failure_on_windows_names_the_snipping_tool() {
    let mut r = rig(HotkeyPlatform::Windows);
    // Windows 11 holds bare PrtSc for the Snipping Tool.
    r.os.occupy("PrintScreen");
    r.update(defaults(HotkeyPlatform::Windows), true);
    let seen = r.failed.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert!(seen[0].text.contains("Snipping Tool"));
}

/// Covers: [FS-03-04][FS-03-10]
/// Ports: R4-13 hotkey-workflow-services#15 hotkey-workflow-services#16
#[test]
fn failed_message_lists_failures_with_the_os_causes() {
    // One failure: singular, no OS cause.
    let one = failed_message(&["[Ctrl + PrtSc] Region capture".into()], false, false);
    assert_eq!(one.title, "ShareX - Hotkey registration failed");
    assert!(
        one.text
            .starts_with("Unable to register hotkey:\n\n[Ctrl + PrtSc] Region capture\n\n")
    );
    assert!(!one.text.contains("Snipping Tool"));
    // Two failures on Windows: plural and the Snipping Tool cause.
    let two = failed_message(&["[A] One".into(), "[B] Two".into()], true, false);
    assert!(
        two.text
            .contains("Unable to register hotkeys:\n\n[A] One\n[B] Two")
    );
    assert!(two.text.contains("Snipping Tool"));
    // macOS: its own cause, none of the Windows one.
    let mac = failed_message(&["[Ctrl + Option + 1] Region capture".into()], false, true);
    assert!(
        mac.text.contains("Keyboard Shortcuts") && mac.text.contains("Privacy & Security > Accessibility")
    );
    assert!(!mac.text.contains("Snipping Tool"));
    assert!(
        !failed_message(&["[A] One".into()], false, false)
            .text
            .contains("Accessibility")
    );
}

/// Covers: [F-HK-05][FS-03-02][FS-03-07]
/// Ports: R4-13 hotkey-workflow-services#12
#[test]
fn toggling_off_keeps_only_the_disable_hotkeys_workflow_registered() {
    let mut r = rig(HotkeyPlatform::Windows);
    // Five defaults plus a toggle workflow on Ctrl+F9.
    let mut entries = defaults(HotkeyPlatform::Windows);
    entries.push(entry(5, "DisableHotkeys", "F9", true));
    r.update(entries, true);
    assert_eq!(r.registered(6), [true; 6]);
    // Off: only the toggle workflow stays registered.
    let off = r.run(Origin::Ui, "hotkeys.toggle_disabled", json!(null)).unwrap();
    assert_eq!(off, json!(true));
    assert_eq!(r.registered(6), [false, false, false, false, false, true]);
    assert!(r.state().disabled);
    // On again: everything registered.
    let on = r.run(Origin::Ui, "hotkeys.toggle_disabled", json!(null)).unwrap();
    assert_eq!(on, json!(false));
    assert_eq!(r.registered(6), [true; 6]);
    // Both toggles were announced, in order.
    let seen = r.toggled.lock().unwrap().clone();
    assert_eq!(
        seen.iter()
            .map(|t| (t.disabled, t.text.as_str()))
            .collect::<Vec<_>>(),
        [(true, "Hotkeys disabled."), (false, "Hotkeys enabled.")]
    );
    assert_eq!(toggled_text(true), "Hotkeys disabled.");
    assert_eq!(toggled_text(false), "Hotkeys enabled.");
}

/// Covers: [FS-03-08]
/// Ports: R4-13 hotkey-workflow-services#17
#[test]
fn registering_again_after_a_change_drops_the_removed_workflow() {
    let mut r = rig(HotkeyPlatform::Windows);
    r.update(defaults(HotkeyPlatform::Windows), true);
    // The list after removing the first workflow: the rest move up and are numbered again.
    let mut shorter = defaults(HotkeyPlatform::Windows);
    shorter.remove(0);
    // Renumber from zero.
    for (i, e) in shorter.iter_mut().enumerate() {
        e["index"] = json!(i);
    }
    r.update(shorter, true);
    assert_eq!(r.state().statuses.len(), 4);
    // The old fifth id is gone from the OS.
    assert_eq!(r.os.status("workflow:4"), HotkeyStatus::Unregistered);
}

/// Edge cases: stale and foreign presses are ignored.
#[test]
fn stale_and_foreign_presses_do_nothing() {
    let mut r = rig(HotkeyPlatform::Windows);
    // Five workflows are registered.
    r.update(defaults(HotkeyPlatform::Windows), true);
    // Unknown index, other prefix, bad number, empty.
    for id in ["workflow:9", "other:1", "workflow:x", ""] {
        r.run(Origin::Hotkey, "hotkeys.press", json!({ "id": id, "atMs": 1 }))
            .unwrap();
    }
    assert!(r.triggered().is_empty());
}

/// Edge case: a key the OS cannot spell is a failed registration, not silently dropped.
#[test]
fn a_key_without_an_accelerator_is_invalid() {
    let mut r = rig(HotkeyPlatform::Windows);
    r.update(vec![entry(0, "OCR", "Pause", true)], true);
    assert_eq!(r.state().statuses, [Status::Invalid]);
    assert_eq!(r.failed.lock().unwrap().len(), 1);
}

/// Covers: [F-HK-09][S-SET-03] the settings window reads the registration outcome from the shared view
#[test]
fn the_shared_view_reports_each_workflows_registration_and_the_disabled_switch() {
    use sx_contracts::shared::hotkey_status::{HotkeyOutcome, HotkeyStatus};
    let mut r = rig(HotkeyPlatform::Windows);
    // 1. One bound workflow and one without a key
    r.update(
        vec![
            entry(0, "PrintScreen", "PrintScreen", true),
            entry(1, "OCR", "", false),
        ],
        false,
    );
    let view = r.k.view().get::<HotkeyStatus>().unwrap().clone();
    assert!(view.enabled);
    assert_eq!(
        view.outcomes,
        vec![HotkeyOutcome::Registered, HotkeyOutcome::NotConfigured]
    );
    // 2. Turning the hotkeys off shows in the view
    r.run(Origin::Ui, "hotkeys.toggle_disabled", Value::Null).unwrap();
    assert!(!r.k.view().get::<HotkeyStatus>().unwrap().enabled);
}

/// Covers: [FS-03-07][FS-04-01]
/// Original: `HotkeyType.DisableHotkeys` runs `TaskHelpers.ToggleHotkeys(taskSettings)`.
#[test]
fn the_disable_hotkeys_job_has_a_handler() {
    let mut r = rig(HotkeyPlatform::Windows);
    // The jobs feature looks the handler up by job; without one the job answers "not handled".
    assert_eq!(
        r.k.dispatcher()
            .registry()
            .handler_for(sx_contracts::jobs::JobKind::DisableHotkeys),
        Some("hotkeys.disable_job")
    );
}

/// Covers: [FS-03-07][FS-04-01]
/// Ports: `$TS apps/desktop/src/main/index.ts` `services.jobs.register("DisableHotkeys", …toggleDisabled(generalSettings))`
#[test]
fn the_disable_hotkeys_job_toggles_the_hotkeys_and_passes_the_workflows_general_settings() {
    let mut r = rig(HotkeyPlatform::Windows);
    let mut entries = defaults(HotkeyPlatform::Windows);
    entries.push(entry(5, "DisableHotkeys", "F9", true));
    r.update(entries, true);
    assert_eq!(r.registered(6), [true; 6]);
    // 1. What the jobs feature hands its handler: the job, the effective task settings and where it came from.
    let params = json!({
        "job": "DisableHotkeys",
        "taskSettings": { "Job": "DisableHotkeys", "GeneralSettings": {
            "PlaySoundAfterAction": false,
            "ToastWindowDuration": 7.5,
            "ToastWindowButtons": [{ "Action": "CloseNotification", "DismissNotification": false }],
        } },
        "file": null,
        "workflow": { "index": 5, "description": "" },
        "mainWindow": false,
    });
    // 2. Off: only the toggle workflow stays registered, and the job's own notification settings travel with the event.
    r.run(Origin::Job, "hotkeys.disable_job", params.clone()).unwrap();
    assert!(r.state().disabled);
    assert_eq!(r.registered(6), [false, false, false, false, false, true]);
    let seen = r.toggled.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].text, "Hotkeys disabled.");
    // The PascalCase file keys became the camelCase keys the notifications feature reads, nested ones too.
    assert_eq!(
        seen[0].settings,
        Some(json!({
            "playSoundAfterAction": false,
            "toastWindowDuration": 7.5,
            "toastWindowButtons": [{ "action": "CloseNotification", "dismissNotification": false }],
        }))
    );
    // 3. A second press turns them on again: it is the same toggle as the tray's.
    r.run(Origin::Job, "hotkeys.disable_job", params).unwrap();
    assert!(!r.state().disabled);
    assert_eq!(r.registered(6), [true; 6]);
    assert_eq!(r.toggled.lock().unwrap()[1].text, "Hotkeys enabled.");
}

/// Edge cases: settings the job cannot read are no settings, never an error (the toggle still happens).
#[test]
fn the_disable_hotkeys_job_without_readable_general_settings_still_toggles() {
    let mut r = rig(HotkeyPlatform::Windows);
    r.update(defaults(HotkeyPlatform::Windows), true);
    // Missing settings, a null section and a section that is not an object each mean "the defaults apply".
    for task_settings in [
        json!(null),
        json!({}),
        json!({ "GeneralSettings": null }),
        json!({ "GeneralSettings": 5 }),
    ] {
        r.run(
            Origin::Job,
            "hotkeys.disable_job",
            json!({ "job": "DisableHotkeys", "taskSettings": task_settings }),
        )
        .unwrap();
        let last = r.toggled.lock().unwrap().last().cloned().unwrap();
        assert_eq!(last.settings, None, "{task_settings}");
    }
    // Four runs, so the hotkeys are back on.
    assert!(!r.state().disabled);
    assert_eq!(r.toggled.lock().unwrap().len(), 4);
    // A call with no params at all is also a toggle.
    r.run(Origin::Job, "hotkeys.disable_job", json!({})).unwrap();
    assert!(r.state().disabled);
}
