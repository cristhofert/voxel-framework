//! Keeps `tests/it/doc_snippets.rs` in step with the Rust blocks of the docs.
//!
//! Every ` ```rust ` block of `README.md`, `AGENTS.md` and `docs/*.md` is
//! copied into `tests/it/doc_snippets.rs` as the body of one function, so that
//! `cargo test` and `cargo check --all-targets` compile it. The functions are
//! never called: the snippets are compiled, not run.
//!
//! The function sees `bevy::prelude::*` and `voxel_framework::prelude::*`.
//! A snippet that uses `app.` receives `app: &mut App`, one that uses
//! `commands.` receives `mut commands: Commands`. HTML comments on the lines
//! right before the fence, which no Markdown renderer shows, give the rest:
//!
//! - `<!-- snippet-params: mut registry: ResMut<HudRegistry> -->` adds
//!   parameters, for the names a fragment uses without declaring them;
//! - `<!-- snippet-features: asteroid -->` compiles the snippet only with
//!   those Cargo features;
//! - `<!-- snippet-impl: MyItem -->` puts the snippet, a method, in an
//!   inherent `impl MyItem` block instead of a function;
//! - `<!-- snippet-skip: <reason> -->` leaves the snippet out; the reason is
//!   copied into the generated file.
//!
//! A snippet that uses `?` returns `Result<(), Box<dyn std::error::Error>>`.
//! The example types and systems the docs name without defining them
//! (`MyVoxel`, `MyItem`, `register_hud`, …) are in
//! `tests/it/doc_snippets_fixtures/mod.rs`.
//!
//! When this test fails, regenerate the file and commit it:
//!
//! ```sh
//! UPDATE_DOC_SNIPPETS=1 cargo test --test it doc_snippet_sync
//! ```

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

const GENERATED: &str = "tests/it/doc_snippets.rs";

/// A Rust block of a document and what its comments ask for.
struct Snippet {
    /// File name with every non-alphanumeric character turned into `_`.
    source: String,
    /// 1-based index of the block within its file.
    index: usize,
    code: String,
    params: Vec<String>,
    features: Vec<String>,
    impl_for: Option<String>,
    skip: Option<String>,
}

fn documents(root: &Path) -> Vec<PathBuf> {
    let mut docs: Vec<PathBuf> = fs::read_dir(root.join("docs"))
        .expect("docs/ is readable")
        .map(|entry| entry.expect("docs/ entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    docs.sort();
    let mut all = vec![root.join("README.md"), root.join("AGENTS.md")];
    all.extend(docs);
    all
}

fn snippets_of(root: &Path, path: &Path) -> Vec<Snippet> {
    let relative = path.strip_prefix(root).expect("document under the root");
    let source: String = relative
        .to_string_lossy()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let text = fs::read_to_string(path).expect("document is readable");
    let lines: Vec<&str> = text.lines().collect();
    let mut snippets = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let is_rust_fence = line
            .strip_prefix("```rust")
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(','));
        if !is_rust_fence {
            i += 1;
            continue;
        }
        let (mut params, mut features, mut impl_for, mut skip) =
            (Vec::new(), Vec::new(), None, None);
        for comment in lines[..i].iter().rev() {
            let Some(inner) = comment
                .trim()
                .strip_prefix("<!--")
                .and_then(|c| c.strip_suffix("-->"))
            else {
                break;
            };
            let inner = inner.trim();
            if let Some(value) = inner.strip_prefix("snippet-params:") {
                params.push(value.trim().to_owned());
            } else if let Some(value) = inner.strip_prefix("snippet-features:") {
                features.extend(value.split(',').map(|f| f.trim().to_owned()));
            } else if let Some(value) = inner.strip_prefix("snippet-impl:") {
                impl_for = Some(value.trim().to_owned());
            } else if let Some(value) = inner.strip_prefix("snippet-skip:") {
                skip = Some(value.trim().to_owned());
            }
        }
        let start = i + 1;
        let end = (start..lines.len())
            .find(|&j| lines[j].starts_with("```"))
            .unwrap_or_else(|| panic!("{}:{}: unclosed fence", relative.display(), i + 1));
        let code = lines[start..end].join("\n");
        snippets.push(Snippet {
            source: source.clone(),
            index: snippets.len() + 1,
            code,
            params,
            features,
            impl_for,
            skip,
        });
        i = end + 1;
    }
    snippets
}

/// Whether `code` uses `name.` as a value of its own (not `x.name.`).
fn uses(code: &str, name: &str) -> bool {
    let pattern = format!("{name}.");
    code.match_indices(&pattern).any(|(at, _)| {
        code[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '.'))
    })
}

fn generate(root: &Path) -> String {
    let mut out = String::from(
        "//! Generated by `tests/it/doc_snippet_sync.rs` from the Rust blocks of the\n\
         //! docs. Do not edit: change the document, then run\n\
         //! `UPDATE_DOC_SNIPPETS=1 cargo test --test it doc_snippet_sync`.\n\
         //!\n\
         //! Each function holds one snippet. They are compiled, never called.\n\
         \n\
         #![cfg(all(\n\
         \x20   feature = \"items\",\n\
         \x20   feature = \"crafting\",\n\
         \x20   feature = \"mobs\",\n\
         \x20   feature = \"ui\",\n\
         \x20   feature = \"audio\"\n\
         ))]\n\
         \n\
         #[path = \"doc_snippets_fixtures/mod.rs\"]\n\
         mod fixtures;\n\
         \n\
         #[rustfmt::skip]\n\
         #[allow(warnings, clippy::all, clippy::pedantic)]\n\
         mod snippets {\n\
         use bevy::prelude::*;\n\
         use voxel_framework::prelude::*;\n\
         use super::fixtures::*;\n",
    );
    for path in documents(root) {
        for snippet in snippets_of(root, &path) {
            let name = format!("{}_{:03}", snippet.source, snippet.index);
            out.push('\n');
            if let Some(reason) = &snippet.skip {
                writeln!(out, "// {name}: not compiled: {reason}").unwrap();
                continue;
            }
            let mut params = Vec::new();
            if uses(&snippet.code, "app") {
                params.push("app: &mut App".to_owned());
            }
            if uses(&snippet.code, "commands") {
                params.push("mut commands: Commands".to_owned());
            }
            params.extend(snippet.params.iter().cloned());
            if !snippet.features.is_empty() {
                let list: Vec<String> = snippet
                    .features
                    .iter()
                    .map(|f| format!("feature = \"{f}\""))
                    .collect();
                writeln!(out, "#[cfg(all({}))]", list.join(", ")).unwrap();
            }
            if let Some(target) = &snippet.impl_for {
                writeln!(out, "// {name}\nimpl {target} {{").unwrap();
                out.push_str(&snippet.code);
                out.push_str("\n}\n");
                continue;
            }
            if snippet.code.contains(")?") {
                writeln!(
                    out,
                    "fn {name}({}) -> Result<(), Box<dyn std::error::Error>> {{",
                    params.join(", ")
                )
                .unwrap();
                out.push_str(&snippet.code);
                out.push_str("\nOk(())\n}\n");
                continue;
            }
            writeln!(out, "fn {name}({}) {{", params.join(", ")).unwrap();
            out.push_str(&snippet.code);
            out.push_str("\n}\n");
        }
    }
    out.push_str("}\n");
    out
}

#[test]
fn doc_snippets_are_up_to_date() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let expected = generate(root);
    let path = root.join(GENERATED);
    if std::env::var_os("UPDATE_DOC_SNIPPETS").is_some() {
        fs::write(&path, &expected).expect("write the generated snippets");
        return;
    }
    let actual = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        actual == expected,
        "{GENERATED} is out of date with the docs. Run \
         `UPDATE_DOC_SNIPPETS=1 cargo test --test it doc_snippet_sync` and commit the result."
    );
}

#[test]
fn a_snippet_uses_a_name_only_as_its_own_value() {
    assert!(uses("app.add_plugins(X);", "app"));
    assert!(uses("let x = 1;\n    app.insert_resource(Y);", "app"));
    assert!(!uses("self.app.update();", "app"));
    assert!(!uses("my_app.update();", "app"));
}
