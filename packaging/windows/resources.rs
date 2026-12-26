//! Icon and version information of the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=packaging/windows");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("packaging/windows/jobfinder.ico")
            .set("ProductName", "JobFINDER")
            .set("FileDescription", "JobFINDER")
            .set(
                "LegalCopyright",
                "Copyright (C) 2026 justStellaxo, AGPL-3.0-or-later",
            );
        if let Err(err) = resource.compile() {
            println!("cargo:warning=Programmsymbol nicht eingebettet: {err}");
        }
    }
}
