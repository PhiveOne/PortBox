// Gives the .exe PortBox's icon.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        winresource::WindowsResource::new().set_icon("assets/icon.ico").set("ProductName", "PortBox").set("FileDescription", "PortBox").compile().unwrap();
    }
}
