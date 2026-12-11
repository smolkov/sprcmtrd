//! Keeps the library usable by any interface: no UI or runtime dependency,
//! and its modules in layers.

use std::path::{Path, PathBuf};

/// The dependencies the library may have. None of them draws, parses a
/// command line or brings an async runtime; keep it that way.
const DEPENDENCIES: &[&str] = &[
    "jiff",
    "memmap2",
    "regex",
    "serde",
    "serde_json",
    "thiserror",
    "toml",
    "tracing",
];

/// Modules each module may use (besides itself).
const ALLOWED: &[(&str, &[&str])] = &[
    ("error", &[]),
    ("comtrade", &["error"]),
    ("analysis", &["comtrade"]),
    ("format", &["comtrade"]),
    ("select", &["analysis", "comtrade", "format"]),
    ("theme", &[]),
    ("view", &["analysis", "comtrade", "error", "format"]),
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The `.rs` files of the module `name`.
fn files(name: &str) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let file = root().join("src").join(format!("{name}.rs"));
    if file.exists() {
        return vec![file];
    }
    let mut out = Vec::new();
    walk(&root().join("src").join(name), &mut out);
    out
}

/// The `crate::<module>` names in `text`.
fn crate_modules(text: &str) -> Vec<&str> {
    text.match_indices("crate::")
        .map(|(i, p)| {
            let rest = &text[i + p.len()..];
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_');
            &rest[..end.unwrap_or(rest.len())]
        })
        .collect()
}

#[test]
fn only_the_allowed_dependencies() {
    let text = std::fs::read_to_string(root().join("Cargo.toml")).unwrap();
    let manifest: toml::Table = text.parse().unwrap();
    let wrong: Vec<_> = manifest["dependencies"]
        .as_table()
        .unwrap()
        .keys()
        .filter(|name| !DEPENDENCIES.contains(&name.as_str()))
        .collect();
    assert!(wrong.is_empty(), "not for the library: {wrong:?}");
}

#[test]
fn modules_only_use_what_they_may() {
    let mut wrong = Vec::new();
    let mut seen = 0;
    for (module, allowed) in ALLOWED {
        for file in files(module) {
            let text = std::fs::read_to_string(&file).unwrap();
            for used in crate_modules(&text) {
                seen += 1;
                // The documentation of the error type links to its users.
                let documented = *module == "error" && used == "comtrade";
                if used != *module && !allowed.contains(&used) && !documented {
                    wrong.push(format!("{} uses crate::{used}", file.display()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "layering broken:\n{}", wrong.join("\n"));
    assert!(seen > 10, "the check sees no paths");
}

#[test]
fn every_module_is_in_a_layer() {
    let lib = std::fs::read_to_string(root().join("src/lib.rs")).unwrap();
    for module in lib.lines().filter_map(|l| l.strip_prefix("pub mod ")) {
        let module = module.trim_end_matches(';');
        assert!(ALLOWED.iter().any(|(m, _)| *m == module), "{module} has no layer");
    }
}

#[test]
fn nothing_is_printed() {
    let mut wrong = Vec::new();
    for (module, _) in ALLOWED {
        for file in files(module) {
            let text = std::fs::read_to_string(&file).unwrap();
            let printed = text.lines().any(|l| {
                let code = l.split("//").next().unwrap_or("");
                ["print!(", "println!(", "eprint!(", "eprintln!("]
                    .iter()
                    .any(|p| code.contains(p))
            });
            if printed {
                wrong.push(file);
            }
        }
    }
    assert!(wrong.is_empty(), "printing in the library: {wrong:?}");
}
