//! Gives the Windows executable the Notare icon and file details. Other
//! platforms take the window icon at run time (see `icons::brand`).

fn main() {
    println!("cargo:rerun-if-changed=../../design/icons/windows/notare.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../design/icons/windows/notare.ico")
            .set("FileDescription", "Notare")
            .set("ProductName", "Notare");
        if let Err(e) = res.compile() {
            // A missing resource compiler costs the icon, not the build.
            println!("cargo:warning=no Windows icon: {e}");
        }
    }
}
