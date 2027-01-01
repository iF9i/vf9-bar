//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    // Shortcuts keep these numbers across updates. Explorer shows the lowest one on the file.
    r.set_icon_with_id("res/vf9bar.ico", "101")
        .set_icon_with_id("res/vf9bar-dark.ico", "102")
        .set_icon_with_id("res/vf9bar.ico", "103")
        .set_icon_with_id("res/vf9bar.ico", "104")
        .set_icon_with_id("res/vf9bar.ico", "105")
        .set_icon_with_id("res/vf9bar.ico", "106")
        .set_manifest_file("res/vf9bar.manifest")
        .set("ProductName", "VF9 Bar")
        .set("FileDescription", "VF9 Bar")
        .set("CompanyName", "VF9")
        .set("OriginalFilename", "vf9bar.exe")
        .set("InternalName", "vf9bar")
        .set("LegalCopyright", "Based on BirdBar (BlackBird) and Smooth by fursonek and contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
