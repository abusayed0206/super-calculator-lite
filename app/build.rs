fn main() {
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
