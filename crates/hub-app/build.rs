//! Gives datahub.exe its icon in Explorer and the taskbar. A machine without the Windows resource compiler
//! still builds the app, only without that icon.
fn main() {
    println!("cargo:rerun-if-changed=windows/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("windows/icon.ico").set("ProductName", "Data Hub").set("FileDescription", "Data Hub");
        if let Err(e) = res.compile() {
            println!("cargo:warning=the program has no icon: {e}");
        }
    }
}
