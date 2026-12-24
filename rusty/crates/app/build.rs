//! Icon, manifest and version information of the exe (Windows).
fn main() {
    println!("cargo:rerun-if-changed=../../installer/rustycortex.ico"); println!("cargo:rerun-if-changed=../../installer/rustycortex.manifest"); println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../../installer/rustycortex.ico").set_manifest_file("../../installer/rustycortex.manifest").set("ProductName", "rustyCortex").set("FileDescription", "rustyCortex").set("OriginalFilename", "rustycortex.exe").set("InternalName", "rustycortex");
        if let Err(e) = r.compile() { println!("cargo:warning=no exe resources: {e}"); }
    }
}
