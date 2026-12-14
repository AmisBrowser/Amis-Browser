fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest.join("../../assets/amis.ico");
    if !icon.exists() {
        println!("cargo:warning=assets/amis.ico not found; launcher keeps the default icon");
        return;
    }

    let mut resource = winres::WindowsResource::new();
    resource.set_icon(icon.to_str().expect("icon path is UTF-8"));
    resource.set("FileDescription", "Amis Browser portable launcher");
    resource.set("ProductName", "Amis Browser");
    resource.compile().expect("failed to compile Windows resources");
}
