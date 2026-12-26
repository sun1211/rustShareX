//! Structural checks of card R0-03: `layers`, `boundaries`, `contracts`, `duplicates`, `deny`.
//!
//! Original: none. Ported from: `$TS tools/check-layers.mjs`, `check-contracts.mjs` (architect §5, A.12).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;

use syn::visit::Visit;

/// One workspace package as read from `cargo metadata`.
struct Package {
    name: String,
    /// Directory of the package relative to the workspace root, with `/` separators.
    dir: String,
    /// Normal (non-dev) dependency names.
    deps: Vec<String>,
    /// The subset of `deps` that is optional (behind a cargo feature).
    optional: BTreeSet<String>,
}

/// The layer table of `xtask/layers.toml`.
struct Table {
    layers: Vec<(String, i64)>,
    exempt: Vec<String>,
    headless: Vec<String>,
    native: Vec<String>,
    /// Feature crates (directories) whose optional `ui` feature may reach the L4 UI crates.
    ui_features: Vec<String>,
    libs: BTreeMap<String, Vec<String>>,
}

/// Reads the `--root <dir>` option (default: the current directory).
fn root_of(args: &[String]) -> PathBuf {
    // `--root` points the checker at a fixture workspace; the real run uses the cwd.
    match args
        .iter()
        .position(|arg| arg == "--root")
        .and_then(|i| args.get(i + 1))
    {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from("."),
    }
}

/// Converts a TOML array of strings into a `Vec<String>`.
fn strings(value: Option<&toml::Value>) -> Vec<String> {
    // A missing key is an empty list so a fixture can omit sections.
    value
        .and_then(toml::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Loads the layer table from `<root>/layers.toml` or `<root>/xtask/layers.toml`.
fn load_table(root: &Path) -> Result<Table, String> {
    // Fixtures carry their own table at the root; the repository keeps it under xtask/.
    let path = [root.join("layers.toml"), root.join("xtask/layers.toml")]
        .into_iter()
        .find(|p| p.exists())
        .ok_or("layers.toml not found")?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc: toml::Table = text.parse().map_err(|e| format!("{}: {e}", path.display()))?;
    let section = |name: &str| doc.get(name).and_then(toml::Value::as_table);
    let layers = section("layers")
        .map(|t| {
            t.iter()
                .filter_map(|(k, v)| v.as_integer().map(|n| (k.clone(), n)))
                .collect()
        })
        .unwrap_or_default();
    let libs = section("libs")
        .map(|t| t.iter().map(|(k, v)| (k.clone(), strings(Some(v)))).collect())
        .unwrap_or_default();
    Ok(Table {
        layers,
        exempt: strings(section("exempt").and_then(|t| t.get("paths"))),
        headless: strings(section("headless").and_then(|t| t.get("forbidden"))),
        native: strings(section("native_os").and_then(|t| t.get("prefixes"))),
        ui_features: strings(section("ui_features").and_then(|t| t.get("paths"))),
        libs,
    })
}

/// Resolved normal-dependency graph: crate name → dependency names.
type Graph = HashMap<String, Vec<String>>;

/// The manifests of the packages whose sources are in this checkout (members and path dependencies), sorted.
pub(crate) fn local_manifests(root: &Path) -> Result<Vec<String>, String> {
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .output()
        .map_err(|e| format!("cannot start cargo: {e}"))?;
    // A broken manifest is reported with cargo's own message.
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    Ok(manifests_without_source(&json))
}

/// The packages of a `cargo metadata` answer that have no registry source: those are the ones on disk here.
fn manifests_without_source(metadata: &serde_json::Value) -> Vec<String> {
    let mut manifests: Vec<String> = metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|package| package["source"].is_null())
        .filter_map(|package| package["manifest_path"].as_str().map(str::to_owned))
        .collect();
    manifests.sort_unstable();
    manifests
}

/// Runs `cargo metadata` for the workspace and returns the packages plus the resolved graph.
fn metadata(root: &Path) -> Result<(Vec<Package>, Graph), String> {
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .output()
        .map_err(|e| format!("cannot start cargo: {e}"))?;
    // A broken manifest is reported with cargo's own message.
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let workspace_root = json["workspace_root"].as_str().unwrap_or_default().to_owned();
    let members: BTreeSet<&str> = json["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str())
        .collect();
    let mut packages = Vec::new();
    let mut ids = HashMap::new();
    // Keep only workspace members; external crates matter solely through the resolved graph.
    for pkg in json["packages"].as_array().into_iter().flatten() {
        let id = pkg["id"].as_str().unwrap_or_default();
        let name = pkg["name"].as_str().unwrap_or_default().to_owned();
        ids.insert(id.to_owned(), name.clone());
        // Keep only normal dependencies of the package.
        if !members.contains(id) {
            continue;
        }
        let manifest = pkg["manifest_path"].as_str().unwrap_or_default();
        let dir = Path::new(manifest).parent().unwrap_or(Path::new(""));
        let rel = dir.strip_prefix(&workspace_root).unwrap_or(dir);
        let normal: Vec<&serde_json::Value> = pkg["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            // Dev-dependencies (test support) are not part of the shipped layering.
            .filter(|d| d["kind"].is_null())
            .collect();
        let deps = normal
            .iter()
            .filter_map(|d| d["name"].as_str().map(str::to_owned))
            .collect();
        // Optional edges are what a `ui` cargo feature switches on.
        let optional = normal
            .iter()
            .filter(|d| d["optional"].as_bool() == Some(true))
            .filter_map(|d| d["name"].as_str().map(str::to_owned))
            .collect();
        packages.push(Package {
            name,
            dir: rel.to_string_lossy().replace('\\', "/"),
            deps,
            optional,
        });
    }
    let mut graph: HashMap<String, Vec<String>> = HashMap::new();
    // The resolved graph names crates by id; translate to names for the reachability walk.
    for node in json["resolve"]["nodes"].as_array().into_iter().flatten() {
        let from = ids
            .get(node["id"].as_str().unwrap_or_default())
            .cloned()
            .unwrap_or_default();
        let edges = node["deps"].as_array().into_iter().flatten().filter(|d| {
            d["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|k| k["kind"].is_null())
        });
        let targets = edges
            .filter_map(|d| ids.get(d["pkg"].as_str()?).cloned())
            .collect();
        graph.insert(from, targets);
    }
    Ok((packages, graph))
}

/// Layer of a package directory: the longest matching prefix of the table, `None` when exempt or unknown.
fn layer_of(table: &Table, dir: &str) -> Option<i64> {
    table
        .layers
        .iter()
        .filter(|(prefix, _)| dir == prefix || dir.starts_with(&format!("{prefix}/")))
        .max_by_key(|(prefix, _)| prefix.len())
        .map(|(_, level)| *level)
}

/// True when the package directory is a tooling or test crate outside the layer model.
fn is_exempt(table: &Table, dir: &str) -> bool {
    table
        .exempt
        .iter()
        .any(|p| dir == p || dir.starts_with(&format!("{p}/")))
}

/// True when `pkg` is a feature crate whose optional dependency `dep` is its `ui` feature reaching an L4 UI crate
/// (architect §7.10: a feature's UI lives behind a cargo feature, so the headless build never links it).
fn is_ui_feature_edge(table: &Table, pkg: &Package, dep: &Package) -> bool {
    table.ui_features.contains(&pkg.dir)
        && pkg.optional.contains(&dep.name)
        && layer_of(table, &dep.dir) == Some(4)
}

/// Collects the `.rs` files below `dir` with the shared scanner.
fn gather(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    crate::comments::collect_files(dir, &mut files)?;
    Ok(files)
}

/// `cargo xtask layers`: dependencies point only downwards; libraries follow the §5.4 allow-list.
pub fn layers(args: &[String]) -> Result<(), String> {
    let root = root_of(args);
    let table = load_table(&root)?;
    let (packages, _) = metadata(&root)?;
    let by_name: HashMap<&str, &Package> = packages.iter().map(|p| (p.name.as_str(), p)).collect();
    let mut errors = Vec::new();
    // Check every workspace package against the table.
    for pkg in &packages {
        // Tooling crates are outside the model.
        if is_exempt(&table, &pkg.dir) {
            continue;
        }
        // A package missing from the table cannot be layered.
        let Some(level) = layer_of(&table, &pkg.dir) else {
            errors.push(format!(
                "{}: `{}` is in no layer of layers.toml",
                pkg.name, pkg.dir
            ));
            continue;
        };
        // Each workspace dependency edge is checked.
        for dep in pkg.deps.iter().filter_map(|d| by_name.get(d.as_str())) {
            // A normal dependency on a tooling crate would leak test code into a product crate.
            if is_exempt(&table, &dep.dir) {
                errors.push(format!(
                    "{} -> {}: product crate depends on a tooling crate",
                    pkg.name, dep.name
                ));
                continue;
            }
            // The optional `ui` feature of a declared feature crate may use the L4 UI crates.
            if is_ui_feature_edge(&table, pkg, dep) {
                continue;
            }
            let dep_level = layer_of(&table, &dep.dir).unwrap_or(i64::MAX);
            // Strictly lower layers are always fine.
            if dep_level < level {
                continue;
            }
            // Same layer: only library -> library edges of the allow-list (architect §5.4).
            let lib_edge = pkg.dir.starts_with("libs/") && dep.dir.starts_with("libs/");
            let allowed = lib_edge
                && table
                    .libs
                    .get(pkg.dir.trim_start_matches("libs/"))
                    .is_some_and(|list| list.iter().any(|l| l == dep.dir.trim_start_matches("libs/")));
            // The one documented exception: platform traits speak in geometry types (architect §5.1 table, §A.12).
            let platform_geometry = pkg.dir == "crates/platform" && dep.dir == "libs/geometry";
            // The shell draws with the kit's theme and widgets (architect §A.12 dependency table: shell -> ui-kit).
            let shell_kit = pkg.dir == "crates/shell" && dep.dir == "crates/ui-kit";
            // Anything not explicitly allowed is a violation.
            if !allowed && !platform_geometry && !shell_kit {
                errors.push(format!(
                    "{} (L{level}) -> {} (L{dep_level}): upward or sideways dependency",
                    pkg.name, dep.name
                ));
            }
        }
    }
    report("layers", &errors, packages.len())
}

/// `cargo xtask boundaries`: no UI/windowing crate below L4, native OS crates only in `crates/platform`.
pub fn boundaries(args: &[String]) -> Result<(), String> {
    let root = root_of(args);
    let table = load_table(&root)?;
    let (packages, graph) = metadata(&root)?;
    let mut errors = Vec::new();
    // Scan every package for both boundary rules.
    for pkg in &packages {
        let level = layer_of(&table, &pkg.dir);
        // Native OS crates are the platform crate's monopoly.
        if pkg.dir != "crates/platform" && !is_exempt(&table, &pkg.dir) {
            // Test each direct dependency against the native prefixes.
            for dep in &pkg.deps {
                // Matches the bare prefix or a `prefix-` crate such as windows-sys.
                if table
                    .native
                    .iter()
                    .any(|prefix| dep == prefix || dep.starts_with(&format!("{prefix}-")))
                {
                    errors.push(format!(
                        "{}: native OS crate `{dep}` outside crates/platform",
                        pkg.name
                    ));
                }
            }
        }
        // Headless layers L0-L3 must not reach a UI crate, directly or transitively.
        if level.is_some_and(|l| l <= 3) {
            let mut seen = BTreeSet::new();
            // A declared UI-feature crate is walked through its non-optional edges only
            let mut stack = if table.ui_features.contains(&pkg.dir) {
                seen.insert(pkg.name.clone());
                pkg.deps
                    .iter()
                    .filter(|d| !pkg.optional.contains(*d))
                    .cloned()
                    .collect()
            } else {
                vec![pkg.name.clone()]
            };
            // Depth-first walk over the resolved graph.
            while let Some(name) = stack.pop() {
                // The first visit expands the node; repeats are skipped to stay linear.
                if !seen.insert(name.clone()) {
                    continue;
                }
                // A forbidden crate anywhere in the closure is a violation.
                if table.headless.contains(&name) {
                    errors.push(format!("{}: reaches UI/window crate `{name}`", pkg.name));
                }
                stack.extend(graph.get(&name).cloned().unwrap_or_default());
            }
        }
    }
    report("boundaries", &errors, packages.len())
}

/// Finds non-trivial functions in the contracts crate.
struct FnFinder {
    file: String,
    found: Vec<String>,
}

impl<'ast> Visit<'ast> for FnFinder {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        // A free function with a body is logic; only `const fn` constructors are allowed.
        if node.sig.constness.is_none() {
            self.found
                .push(format!("{}: free fn `{}`", self.file, node.sig.ident));
        }
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        // Trait impls (Display, From, Default) are plumbing; inherent impls must be const-only.
        if node.trait_.is_some() {
            return;
        }
        // Inspect each method of the inherent impl.
        for item in &node.items {
            // Non-const methods are behaviour, which contracts must not hold.
            if let syn::ImplItem::Fn(method) = item
                && method.sig.constness.is_none()
            {
                self.found
                    .push(format!("{}: method `{}`", self.file, method.sig.ident));
            }
        }
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        // Test modules may hold helper functions.
        if node.attrs.iter().any(|a| a.path().is_ident("cfg")) {
            return;
        }
        syn::visit::visit_item_mod(self, node);
    }
}

/// `cargo xtask contracts`: `crates/contracts` holds data types and traits only, no behaviour.
// Parse every contracts source file and collect its functions.
pub fn contracts(args: &[String]) -> Result<(), String> {
    let root = root_of(args);
    let files = gather(&root.join("crates/contracts"))?;
    let mut errors = Vec::new();
    // Gather the violations of this file.
    for file in &files {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let tree = syn::parse_file(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut finder = FnFinder {
            file: file.display().to_string(),
            found: Vec::new(),
        };
        finder.visit_file(&tree);
        errors.extend(finder.found);
    }
    report("contracts", &errors, files.len())
}

/// Collects `id: "literal"` struct fields.
struct IdFinder {
    ids: Vec<String>,
}

impl<'ast> Visit<'ast> for IdFinder {
    fn visit_expr_struct(&mut self, node: &'ast syn::ExprStruct) {
        // Look at each field of the struct literal.
        for field in &node.fields {
            // Only the `id` member of a contribution struct names a registry entry.
            if matches!(&field.member, syn::Member::Named(n) if n == "id")
                && let syn::Expr::Lit(lit) = &field.expr
                && let syn::Lit::Str(text) = &lit.lit
            {
                self.ids.push(text.value());
            }
        }
        syn::visit::visit_expr_struct(self, node);
    }
}

/// `cargo xtask duplicates`: contribution ids are unique across every `contributions.rs`.
// Only `contributions.rs` files register ids.
pub fn duplicates(args: &[String]) -> Result<(), String> {
    let root = root_of(args);
    let files = gather(&root)?;
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut errors = Vec::new();
    let mut count = 0;
    // Parse the file and collect its id literals.
    for file in files
        .iter()
        .filter(|f| f.file_name().is_some_and(|n| n == "contributions.rs"))
    {
        count += 1;
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let tree = syn::parse_file(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut finder = IdFinder { ids: Vec::new() };
        finder.visit_file(&tree);
        // Record each id with its owner file.
        for id in finder.ids {
            // The first owner keeps the id; any later file claiming it is a clash.
            if let Some(first) = seen.insert(id.clone(), file.display().to_string()) {
                errors.push(format!("duplicate id `{id}` in {} and {first}", file.display()));
            }
        }
    }
    report("duplicates", &errors, count)
}

/// `cargo xtask deny`: licences, advisories and bans through `cargo-deny`.
pub fn deny(_args: &[String]) -> Result<(), String> {
    let status = Command::new("cargo")
        .args(["deny", "check", "licenses", "bans", "sources"])
        .status()
        .map_err(|e| format!("cannot start cargo: {e}"))?;
    // A missing subcommand also exits non-zero; the hint names the install command.
    if status.success() {
        Ok(())
    } else {
        Err("`cargo deny check` failed (install with `cargo install cargo-deny --locked`)".into())
    }
}

/// Prints the verdict of one check and maps violations to an error.
fn report(name: &str, errors: &[String], scanned: usize) -> Result<(), String> {
    // No violations: one summary line like the other checkers.
    if errors.is_empty() {
        println!("xtask {name}: ok ({scanned} scanned)");
        return Ok(());
    }
    Err(format!(
        "{} violation(s)\n  {}",
        errors.len(),
        errors.join("\n  ")
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn local_manifests_are_the_ones_without_a_registry_source() {
        let metadata = serde_json::json!({ "packages": [
            { "manifest_path": "b/Cargo.toml", "source": null },
            { "manifest_path": "serde/Cargo.toml", "source": "registry+https://github.com/rust-lang/crates.io-index" },
            { "manifest_path": "a/Cargo.toml", "source": null },
        ]});
        assert_eq!(
            super::manifests_without_source(&metadata),
            ["a/Cargo.toml", "b/Cargo.toml"]
        );
    }

    use super::*;

    const TABLE: &str = "[layers]\n\"crates/contracts\"=0\n\"crates/kernel\"=2\n\"features\"=3\n\"apps\"=5\n\
        [exempt]\npaths=[\"stubs\"]\n[headless]\nforbidden=[\"egui\"]\n[native_os]\nprefixes=[\"windows\"]\n\
        [libs]\n";

    /// Writes a throwaway workspace: `(dir, deps)` per crate, plus extra files.
    // Build the file list: manifests first, then fixture extras.
    fn workspace(tag: &str, crates: &[(&str, &[&str])], extra: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-structure-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let members: Vec<String> = crates.iter().map(|(d, _)| format!("\"{d}\"")).collect();
        let mut files = vec![
            (
                "Cargo.toml".to_owned(),
                format!("[workspace]\nresolver=\"3\"\nmembers=[{}]\n", members.join(",")),
            ),
            ("layers.toml".to_owned(), TABLE.to_owned()),
        ];
        // One manifest and an empty lib per crate; the crate name is the last path segment.
        for (dir, deps) in crates {
            let name = dir.rsplit('/').next().unwrap_or(dir);
            let dep_lines: String = deps
                .iter()
                .map(|d| format!("{d} = {{ path = \"{}\" }}\n", rel_to(dir, d)))
                .collect();
            files.push((format!("{dir}/Cargo.toml"), format!(
                "[package]\nname=\"{name}\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\n{dep_lines}")));
            files.push((format!("{dir}/src/lib.rs"), String::new()));
        }
        files.extend(extra.iter().map(|(p, c)| ((*p).to_owned(), (*c).to_owned())));
        // Write every file, creating directories as needed.
        for (path, content) in files {
            let full = root.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, content).unwrap();
        }
        root
    }

    /// Relative path from crate `dir` to the crate named `dep` (all crates sit two levels deep or in stubs/).
    fn rel_to(dir: &str, dep: &str) -> String {
        let depth = dir.matches('/').count() + 1;
        // Known crates map to their directory, stubs live in stubs/.
        let target = match dep {
            "contracts" => "crates/contracts",
            "kernel" => "crates/kernel",
            "feat" => "features/feat",
            // Stubs are two levels above the crate depth.
            "egui" | "windows-sys" => return format!("{}stubs/{dep}", "../".repeat(depth)),
            other => other,
        };
        format!("{}{target}", "../".repeat(depth))
    }

    fn args(root: &Path) -> Vec<String> {
        vec!["--root".into(), root.display().to_string()]
    }

    #[test]
    fn layers_rejects_upward_dependency_and_accepts_downward() {
        // Criterion: contracts -> kernel (L0 -> L2) is rejected; kernel -> contracts passes.
        let bad = workspace(
            "up",
            &[("crates/contracts", &["kernel"]), ("crates/kernel", &[])],
            &[],
        );
        let err = layers(&args(&bad)).unwrap_err();
        assert!(err.contains("upward or sideways"), "{err}");
        let good = workspace(
            "down",
            &[("crates/contracts", &[]), ("crates/kernel", &["contracts"])],
            &[],
        );
        assert!(layers(&args(&good)).is_ok());
    }

    #[test]
    fn layers_rejects_feature_to_feature_dependency() {
        // Criterion: features never depend on other features (architect §5.2).
        let root = workspace(
            "ff",
            &[("features/feat", &[]), ("features/other", &["feat"])],
            &[],
        );
        assert!(layers(&args(&root)).unwrap_err().contains("sideways"));
    }

    #[test]
    fn boundaries_reject_ui_reach_and_native_crates() {
        // Criterion: a feature reaching `egui` and a non-platform crate on `windows-sys` both fail.
        let stubs = [
            (
                "stubs/egui/Cargo.toml",
                "[package]\nname=\"egui\"\nversion=\"0.0.0\"\nedition=\"2024\"\n",
            ),
            ("stubs/egui/src/lib.rs", ""),
            (
                "stubs/windows-sys/Cargo.toml",
                "[package]\nname=\"windows-sys\"\nversion=\"0.0.0\"\nedition=\"2024\"\n",
            ),
            ("stubs/windows-sys/src/lib.rs", ""),
        ];
        let ui = workspace("ui", &[("features/feat", &["egui"])], &stubs);
        assert!(
            boundaries(&args(&ui))
                .unwrap_err()
                .contains("UI/window crate `egui`")
        );
        let native = workspace("native", &[("crates/kernel", &["windows-sys"])], &stubs);
        assert!(
            boundaries(&args(&native))
                .unwrap_err()
                .contains("native OS crate")
        );
        let clean = workspace("clean", &[("crates/kernel", &[])], &stubs);
        assert!(boundaries(&args(&clean)).is_ok());
    }

    #[test]
    fn contracts_reject_logic_but_allow_const_fn_and_trait_impls() {
        // Criterion: a free fn fails; `const fn` and `impl Default` pass.
        let bad = workspace("c-bad", &[("crates/contracts", &[])], &[]);
        std::fs::write(
            bad.join("crates/contracts/src/lib.rs"),
            "pub fn compute() -> u8 { 1 }\n",
        )
        .unwrap();
        assert!(contracts(&args(&bad)).unwrap_err().contains("free fn `compute`"));
        let good = workspace("c-good", &[("crates/contracts", &[])], &[]);
        std::fs::write(
            good.join("crates/contracts/src/lib.rs"),
            "pub struct A;\nimpl A { pub const fn new() -> Self { A } }\nimpl Default for A { fn default() -> Self { A } }\n",
        )
        .unwrap();
        assert!(contracts(&args(&good)).is_ok());
    }

    #[test]
    fn duplicates_reject_repeated_contribution_ids() {
        // Criterion: the same id in two contributions.rs files fails; distinct ids pass.
        let src = |id: &str| format!("fn f() {{ let _ = Item {{ id: \"{id}\" }}; }}\n");
        let bad = workspace("d-bad", &[("features/a", &[]), ("features/b", &[])], &[]);
        std::fs::write(bad.join("features/a/src/contributions.rs"), src("x.y")).unwrap();
        std::fs::write(bad.join("features/b/src/contributions.rs"), src("x.y")).unwrap();
        assert!(
            duplicates(&args(&bad))
                .unwrap_err()
                .contains("duplicate id `x.y`")
        );
        std::fs::write(bad.join("features/b/src/contributions.rs"), src("x.z")).unwrap();
        assert!(duplicates(&args(&bad)).is_ok());
    }

    /// A package with the given optional dependencies.
    fn package(name: &str, dir: &str, optional: &[&str]) -> Package {
        Package {
            name: name.to_owned(),
            dir: dir.to_owned(),
            deps: optional.iter().map(|d| (*d).to_owned()).collect(),
            optional: optional.iter().map(|d| (*d).to_owned()).collect(),
        }
    }

    #[test]
    fn only_the_optional_ui_edge_of_a_declared_ui_feature_may_reach_l4() {
        // Criterion: a declared feature's optional edge to the kit passes; the same edge elsewhere, or a
        // non-optional one, does not.
        let table = Table {
            layers: vec![("features".into(), 3), ("crates/ui-kit".into(), 4)],
            exempt: vec![],
            headless: vec![],
            native: vec![],
            ui_features: vec!["features/domain/main-window".into()],
            libs: BTreeMap::new(),
        };
        let kit = package("sx-ui-kit", "crates/ui-kit", &[]);
        let declared = package("main-window", "features/domain/main-window", &["sx-ui-kit"]);
        let other = package("history", "features/domain/history", &["sx-ui-kit"]);
        let mut required = package("main-window", "features/domain/main-window", &[]);
        required.deps.push("sx-ui-kit".into());
        assert_eq!(
            [
                is_ui_feature_edge(&table, &declared, &kit),
                is_ui_feature_edge(&table, &other, &kit),
                is_ui_feature_edge(&table, &required, &kit)
            ],
            [true, false, false]
        );
    }
}
