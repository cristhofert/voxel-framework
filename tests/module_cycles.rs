//! Fails when a new dependency cycle appears between the top-level modules of
//! `src/`.
//!
//! The graph is read from the sources: an edge `a -> b` exists when code of
//! module `a` (outside comments and `#[cfg(test)]` modules) names
//! `crate::b`. Edges that lie on a cycle and are listed in
//! [`KNOWN_CYCLE_EDGES`] are tolerated: they are the cycles the crate had when
//! this test was written (issue #180). Any other edge on a cycle fails.
//!
//! When the test fails, remove the new dependency (move the shared type to the
//! lower module) rather than adding the edge to the baseline.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Edges that were already on a cycle. Shrink this list when a cycle goes
/// away; do not grow it.
const KNOWN_CYCLE_EDGES: &[(&str, &str)] = &[
    ("audio", "interaction"),
    ("content", "items"),
    ("crafting", "items"),
    ("generator", "world"),
    ("interaction", "content"),
    ("interaction", "items"),
    ("interaction", "player"),
    ("interaction", "world"),
    ("items", "content"),
    ("items", "interaction"),
    ("items", "player"),
    ("items", "world"),
    ("mesh", "generator"),
    ("mesh", "render"),
    ("mesh", "world"),
    ("pause", "world"),
    ("player", "audio"),
    ("player", "pause"),
    ("player", "stats"),
    ("player", "world"),
    ("render", "mesh"),
    ("skybox", "world"),
    ("stats", "content"),
    ("world", "audio"),
    ("world", "content"),
    ("world", "generator"),
    ("world", "items"),
    ("world", "mesh"),
    ("world", "player"),
    ("world", "skybox"),
];

/// Edges issue #180 removed. They must never come back.
const FORBIDDEN_EDGES: &[(&str, &str)] = &[
    ("player", "ui"),
    ("settings", "ui"),
    ("mobs", "lighting"),
    ("world", "crafting"),
    ("world", "interaction"),
    ("pause", "ui"),
    ("pause", "player"),
    ("pause", "settings"),
];

/// Entries of `src/` that are not modules of their own in the graph: the crate
/// root, re-export and classification aggregators, and test helpers.
const IGNORED: &[&str] = &["lib", "prelude", "plugin_category", "test_support"];

type Graph = BTreeMap<String, BTreeSet<String>>;

#[test]
fn no_new_cycles_between_top_level_modules() {
    let graph = module_graph(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").as_path());
    let on_cycle = edges_on_cycles(&graph);
    let known: BTreeSet<(String, String)> = KNOWN_CYCLE_EDGES
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();

    let new: Vec<_> = on_cycle.difference(&known).collect();
    let gone: Vec<_> = known.difference(&on_cycle).collect();
    if !gone.is_empty() {
        println!("baseline edges no longer on a cycle (remove them from KNOWN_CYCLE_EDGES):");
        for (a, b) in &gone {
            println!("  {a} -> {b}");
        }
    }
    assert!(
        new.is_empty(),
        "new dependency cycle between top-level modules; edges on a cycle not in the baseline:\n{}",
        new.iter()
            .map(|(a, b)| format!("  {a} -> {b}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn removed_edges_stay_removed() {
    let graph = module_graph(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").as_path());
    let present: Vec<String> = FORBIDDEN_EDGES
        .iter()
        .filter(|(a, b)| graph.get(*a).is_some_and(|deps| deps.contains(*b)))
        .map(|(a, b)| format!("  {a} -> {b}"))
        .collect();
    assert!(
        present.is_empty(),
        "dependencies removed by #180 are back:\n{}",
        present.join("\n")
    );
}

#[test]
fn cycle_detection_finds_a_two_module_cycle() {
    let mut graph = Graph::new();
    graph.entry("a".into()).or_default().insert("b".into());
    graph.entry("b".into()).or_default().insert("a".into());
    graph.entry("b".into()).or_default().insert("c".into());
    let edges = edges_on_cycles(&graph);
    assert!(edges.contains(&("a".into(), "b".into())));
    assert!(edges.contains(&("b".into(), "a".into())));
    assert!(!edges.contains(&("b".into(), "c".into())));
}

#[test]
fn scanner_skips_comments_strings_and_test_modules() {
    let source = r#"
use crate::alpha::Thing;
use crate::{beta, gamma::G};
// crate::commented
/// [`X`](crate::doc_link)
fn f() { let s = "crate::in_string { "; let c = '{'; }
#[cfg(test)]
mod tests {
    use crate::test_only;
    fn g() { if true { } }
}
fn h() -> crate::delta::D { todo!() }
"#;
    let deps = dependencies_of(source);
    let expected: BTreeSet<String> = ["alpha", "beta", "gamma", "delta"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(deps, expected);
}

// ─── Graph building ───────────────────────────────────────────────────────────

fn module_graph(src: &Path) -> Graph {
    let mut graph = Graph::new();
    for entry in fs::read_dir(src).expect("read src/") {
        let path = entry.expect("dir entry").path();
        let name = if path.is_dir() {
            path.file_name().unwrap().to_string_lossy().into_owned()
        } else if path.extension().is_some_and(|e| e == "rs") {
            path.file_stem().unwrap().to_string_lossy().into_owned()
        } else {
            continue;
        };
        if IGNORED.contains(&name.as_str()) {
            continue;
        }
        let deps = graph.entry(name.clone()).or_default();
        for file in rust_files(&path) {
            let source = fs::read_to_string(&file).expect("read source");
            deps.extend(dependencies_of(&source));
        }
        deps.remove(&name);
    }
    // Only edges between modules of the graph count (drops `crate::profile_span`
    // macros and the ignored aggregators).
    let names: BTreeSet<String> = graph.keys().cloned().collect();
    for deps in graph.values_mut() {
        deps.retain(|d| names.contains(d));
    }
    graph
}

fn rust_files(path: &Path) -> Vec<std::path::PathBuf> {
    if path.is_file() {
        return vec![path.to_path_buf()];
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(path).expect("read module dir") {
        let p = entry.expect("dir entry").path();
        if p.is_dir() {
            files.extend(rust_files(&p));
        } else if p.extension().is_some_and(|e| e == "rs") {
            files.push(p);
        }
    }
    files
}

/// Top-level module names the code of `source` refers to through `crate::`.
fn dependencies_of(source: &str) -> BTreeSet<String> {
    let code = strip_test_modules(&strip_comments_and_literals(source));
    let mut deps = BTreeSet::new();
    let mut rest = code.as_str();
    while let Some(pos) = rest.find("crate::") {
        // `$crate::` is a macro path to this crate, also a dependency.
        let after = &rest[pos + "crate::".len()..];
        if let Some(group) = after.strip_prefix('{') {
            let end = group.find('}').unwrap_or(group.len());
            for item in group[..end].split(',') {
                if let Some(name) = leading_ident(item.trim()) {
                    deps.insert(name);
                }
            }
        } else if let Some(name) = leading_ident(after) {
            deps.insert(name);
        }
        rest = after;
    }
    deps
}

fn leading_ident(s: &str) -> Option<String> {
    let ident: String = s
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    (!ident.is_empty()).then_some(ident)
}

/// Replaces comments with nothing and the contents of string and char
/// literals with spaces, so braces and paths inside them are ignored.
fn strip_comments_and_literals(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
        } else if c == 'r' && (next == Some('"') || next == Some('#')) && is_raw_start(&chars, i) {
            // Raw string: r"..." or r#"..."#.
            let mut j = i + 1;
            let mut hashes = 0;
            while chars.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            j += 1; // opening quote
            loop {
                if j >= chars.len() {
                    break;
                }
                if chars[j] == '"' && (0..hashes).all(|k| chars.get(j + 1 + k) == Some(&'#')) {
                    j += 1 + hashes;
                    break;
                }
                j += 1;
            }
            out.push_str("\"\"");
            i = j;
        } else if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
            out.push_str("\"\"");
        } else if c == '\'' && is_char_literal(&chars, i) {
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                if chars[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
            out.push_str("' '");
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// `r"` / `r#"` starts a raw string only when `r` is not the end of an
/// identifier and the hashes are followed by a quote.
fn is_raw_start(chars: &[char], i: usize) -> bool {
    if i > 0 && (chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_') {
        return false;
    }
    let mut j = i + 1;
    while chars.get(j) == Some(&'#') {
        j += 1;
    }
    chars.get(j) == Some(&'"')
}

/// Tells a char literal (`'a'`, `'\n'`, `'{'`) from a lifetime (`'a`).
fn is_char_literal(chars: &[char], i: usize) -> bool {
    match chars.get(i + 1) {
        Some('\\') => true,
        Some(_) => chars.get(i + 2) == Some(&'\''),
        None => false,
    }
}

/// Removes every `#[cfg(test)]` item that is a `mod … { … }` block.
fn strip_test_modules(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut rest = code;
    while let Some(pos) = rest.find("#[cfg(test)]") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + "#[cfg(test)]".len()..];
        let trimmed = after.trim_start();
        let is_mod = trimmed.starts_with("mod ") || trimmed.starts_with("pub mod ");
        let brace = trimmed.find('{');
        let semi = trimmed.find(';');
        match (is_mod, brace) {
            (true, Some(b)) if semi.is_none_or(|s| s > b) => {
                let body = &trimmed[b..];
                let mut depth = 0usize;
                let mut end = body.len();
                for (k, ch) in body.char_indices() {
                    match ch {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                end = k + 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                rest = &body[end..];
            }
            _ => {
                // `#[cfg(test)] mod name;` or a gated item: keep scanning after
                // the attribute. A `mod name;` file is scanned on its own.
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

// ─── Cycles ───────────────────────────────────────────────────────────────────

/// Edges whose two ends are in the same strongly connected component.
fn edges_on_cycles(graph: &Graph) -> BTreeSet<(String, String)> {
    let component = tarjan(graph);
    let mut edges = BTreeSet::new();
    for (a, deps) in graph {
        for b in deps {
            if component.get(a) == component.get(b) {
                edges.insert((a.clone(), b.clone()));
            }
        }
    }
    edges
}

/// Component id of every node (Tarjan's algorithm).
fn tarjan(graph: &Graph) -> BTreeMap<String, usize> {
    struct State<'g> {
        graph: &'g Graph,
        index: usize,
        indices: BTreeMap<&'g str, usize>,
        low: BTreeMap<&'g str, usize>,
        stack: Vec<&'g str>,
        on_stack: BTreeSet<&'g str>,
        component: BTreeMap<String, usize>,
        next_component: usize,
    }
    fn visit<'g>(s: &mut State<'g>, v: &'g str) {
        s.indices.insert(v, s.index);
        s.low.insert(v, s.index);
        s.index += 1;
        s.stack.push(v);
        s.on_stack.insert(v);
        let graph = s.graph;
        for w in graph.get(v).into_iter().flatten() {
            let w = w.as_str();
            if !s.indices.contains_key(w) {
                visit(s, w);
                let low = s.low[v].min(s.low[w]);
                s.low.insert(v, low);
            } else if s.on_stack.contains(w) {
                let low = s.low[v].min(s.indices[w]);
                s.low.insert(v, low);
            }
        }
        if s.low[v] == s.indices[v] {
            loop {
                let w = s.stack.pop().expect("stack");
                s.on_stack.remove(w);
                s.component.insert(w.to_string(), s.next_component);
                if w == v {
                    break;
                }
            }
            s.next_component += 1;
        }
    }
    let mut s = State {
        graph,
        index: 0,
        indices: BTreeMap::new(),
        low: BTreeMap::new(),
        stack: Vec::new(),
        on_stack: BTreeSet::new(),
        component: BTreeMap::new(),
        next_component: 0,
    };
    for v in graph.keys() {
        if !s.indices.contains_key(v.as_str()) {
            visit(&mut s, v.as_str());
        }
    }
    s.component
}
