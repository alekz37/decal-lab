fn main() {
    #[cfg(windows)]
    {
        let icon_path = std::path::Path::new("../assets/icon.ico");
        println!("cargo:rerun-if-changed=../assets/icon.ico");
        if icon_path.is_file() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("../assets/icon.ico");
            if let Err(e) = res.compile() {
                println!("cargo:warning=Could not embed Windows icon resource: {e}");
            }
        }
    }
}
