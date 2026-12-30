fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let version = env!("CARGO_PKG_VERSION");
    let macros = [format!("VERSION_TEXT=\"{version}\""), format!("VERSION_NUMBERS={},0", version.replace('.', ","))];
    embed_resource::compile("app.rc", macros).manifest_required().expect("icon, manifest and version");
}
