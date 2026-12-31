fn main() {
    // The mod goes inside the .exe, so players never need a separate file. Without
    // a built jar the slot stays empty and the launcher looks for one on disk.
    println!("cargo:rerun-if-changed=cookie-client-mod.jar");
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let jar = std::fs::read("cookie-client-mod.jar").unwrap_or_default();
    std::fs::write(std::path::Path::new(&out).join("mod.jar"), jar).expect("write mod.jar");

    // Gives the .exe the cookie icon on Windows.
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/icons/cookie.ico");
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icons/cookie.ico");
        if let Err(error) = resource.compile() {
            println!("cargo:warning=icoon niet toegevoegd: {error}");
        }
    }
}
