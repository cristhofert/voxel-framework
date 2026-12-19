//! The integration tests, built as one binary: each test binary links Bevy
//! statically, so one binary instead of one per file keeps `cargo test` from
//! writing and linking several of them. Run one module with
//! `cargo test --test it <module>::`.

mod changelog_fragments;
mod doc_snippet_sync;
mod doc_snippets;
mod headless;
mod integration_tests;
mod module_cycles;
mod prelude_surface;
