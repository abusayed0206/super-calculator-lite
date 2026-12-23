fn main() {
    // `web`: the app in a browser. `faces`: builds that show the face pictures.
    println!("cargo:rustc-check-cfg=cfg(web, faces)");
    let web = std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32");
    if web {
        println!("cargo:rustc-cfg=web");
    }
    if web || std::env::var_os("CARGO_FEATURE_BUNDLED").is_some() {
        println!("cargo:rustc-cfg=faces");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .set("ProductName", "Super Calculator")
            .set("FileDescription", "Super Calculator")
            .compile()
            .expect("Windows resources");
    }
}
