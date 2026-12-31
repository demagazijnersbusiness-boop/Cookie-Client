fn main() {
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
