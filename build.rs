//! Intègre l'icône et les informations de l'auteur dans l'exécutable Windows.

#[path = "src/icon.rs"]
mod icon;

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ico = out.join("batterycheck.ico");
    std::fs::write(&ico, icon::ico(&[16, 24, 32, 48, 64, 128, 256])).expect("écriture de l'icône");

    let version = env!("CARGO_PKG_VERSION");
    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico.to_str().unwrap())
        .set_language(0x040C) // français (France)
        .set("ProductName", "BatteryCheck")
        .set("FileDescription", "BatteryCheck — santé de la batterie")
        .set("CompanyName", "Harouna")
        .set("LegalCopyright", "© 2026 Harouna")
        .set("ProductVersion", version)
        .set("FileVersion", version);
    if let Err(e) = res.compile() {
        println!("cargo:warning=icône non intégrée : {e}");
    }
}
