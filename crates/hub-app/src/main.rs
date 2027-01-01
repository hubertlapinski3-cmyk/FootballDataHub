//! Desktop runner (same UI as Android): a macOS, Windows or Linux window.
// Windows: no console window behind the app when it is started from Explorer
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    let root = hub_app::default_data_dir();
    eframe::run_native("Data Hub", hub_app::native_options(), Box::new(move |cc| {
        let mut app = hub_app::App::new(&cc.egui_ctx, root);
        app.auto_crests = true;
        app.gl_stage = cc.gl.is_some();
        hub_app::App::warm_up();
        Ok(Box::new(app))
    }))
}
