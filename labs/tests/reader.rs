//! The reader lab (specs/LABS.md).

use docrust_labs::fixtures::DOCUMENTS;
use docrust_labs::{LabApp, Loaded, Options, View};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

/// DRE-LABS-1.2: the lab holds every regression document of the repository.
#[test]
fn the_lab_holds_every_regression_document() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/documents");
    let mut on_disk: Vec<String> = std::fs::read_dir(dir)
        .expect("the regression documents")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(".json").map(str::to_owned))
        .collect();
    on_disk.sort();
    let built: Vec<&str> = DOCUMENTS.iter().map(|(name, _)| *name).collect();
    assert_eq!(built, on_disk);
}

/// DRE-LABS-1.1: each document reads, and writes back unchanged, as the lab's status says.
#[test]
fn every_document_reads_and_writes_back_unchanged_in_the_lab() {
    for (name, _) in DOCUMENTS {
        let loaded = Loaded::new(name);
        assert!(loaded.read.is_ok(), "{name}");
        assert!(loaded.unchanged, "{name}");
    }
}

/// DRE-LABS-1.1: the lab draws a document and says it writes back unchanged.
#[test]
fn the_lab_shows_the_document_and_its_round_trip() {
    let options = Options {
        document: "footnote-heavy".to_owned(),
        view: View::Preview,
        ..Options::default()
    };
    let mut app = None;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 800.0))
        .build_ui(move |ui| {
            let app = app.get_or_insert_with(|| LabApp::new(ui.ctx(), options.clone()));
            app.show(ui);
        });
    harness.run();
    harness.get_by_label("Writes back unchanged");
    harness.get_by_label_contains("footnote-heavy · ");
}
