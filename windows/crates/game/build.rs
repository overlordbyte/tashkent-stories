//! Gives the Windows program its icon, and its name and version in the file's properties.
fn main() {
    println!("cargo::rerun-if-changed=../../assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("../../assets/icon.ico").set("ProductName", "GTA in Taşkent").set("FileDescription", "GTA in Taşkent").set("OriginalFilename", "GTA-in-Tashkent.exe");
    r.compile().expect("the icon could not be added");
}
