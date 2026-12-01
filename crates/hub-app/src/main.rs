//! Desktop runner (same UI as Android): a MacBook (or Linux/Windows) window with the phone column centred.
fn main() -> eframe::Result<()> {
    let root = hub_app::default_data_dir();
    eframe::run_native("Data Hub", hub_app::native_options(), Box::new(move |cc| Ok(Box::new(hub_app::App::new(&cc.egui_ctx, root)))))
}
