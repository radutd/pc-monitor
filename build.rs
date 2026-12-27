// Stamps the build date into the app; it is shown as the release date.
fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=assets/app.ico");
    // Put the logo and version details inside the .exe, so Explorer and the taskbar show them.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico")
            .set("ProductName", "PC Monitor")
            .set("FileDescription", "PC Monitor");
        res.compile().expect("could not embed the icon");
    }
    println!("cargo:rustc-env=BUILD_DATE={}", chrono::Local::now().format("%d %b %Y"));
}
