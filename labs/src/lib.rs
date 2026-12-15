//! Labs for docrust-editor (specs/LABS.md).
//!
//! The reader lab reads each regression document of document-editor through `docrust-model`,
//! draws it read-only and shows the stored JSON the writer writes back. Run it natively with
//! `cargo run -p docrust-labs [--doc <name>] [--view stored] [--theme dark] [--flavor shadcn]`.
//! On the web, `tools/build-web.sh` builds the same lab; `?doc=<name>&theme=dark` picks one.

mod app;
pub mod fixtures;
mod preview;

pub use app::{LabApp, Loaded, Options, View};

/// Runs the labs in a native window, reading the options from the command line.
///
/// # Errors
/// When the window or its graphics cannot be created.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_native() -> eframe::Result {
    let options = Options::from_args(std::env::args().skip(1));
    let title = "Reader · docrust-editor labs";
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 800.0])
            .with_title(title),
        ..Default::default()
    };
    eframe::run_native(
        title,
        native,
        Box::new(move |cc| Ok(Box::new(LabApp::new(&cc.egui_ctx, options)))),
    )
}

/// The web entry point: starts the labs on the page's `#lab-canvas`, reading the document,
/// view, theme and flavor from the query string.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start_web() {
    use wasm_bindgen::JsCast as _;
    wasm_bindgen_futures::spawn_local(async {
        let window = web_sys::window().expect("a window");
        let search = window.location().search().unwrap_or_default();
        let params = web_sys::UrlSearchParams::new_with_str(&search).expect("query parameters");
        let mut args = Vec::new();
        for key in ["doc", "view", "theme", "flavor"] {
            if let Some(value) = params.get(key) {
                args.push(format!("--{key}"));
                args.push(value);
            }
        }
        let options = Options::from_args(args.into_iter());
        let canvas = window
            .document()
            .and_then(|document| document.get_element_by_id("lab-canvas"))
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("a canvas with id lab-canvas");
        eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| Ok(Box::new(LabApp::new(&cc.egui_ctx, options)))),
            )
            .await
            .expect("the labs to start");
    });
}
