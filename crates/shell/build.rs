//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/vf9bar.ico")
        .set_manifest_file("res/vf9bar.manifest")
        .set("ProductName", "VF9 Bar")
        .set("FileDescription", "VF9 Bar")
        .set("CompanyName", "VF9")
        .set("OriginalFilename", "vf9bar.exe")
        .set("InternalName", "vf9bar")
        .set("LegalCopyright", "Based on BirdBar and Smooth by fursonek and contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
