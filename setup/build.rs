fn main() {
    println!("cargo:rerun-if-changed=setup.rc");
    println!("cargo:rerun-if-changed=src/setup.html");
    println!("cargo:rerun-if-changed=../assets/app.ico");
    println!("cargo:rerun-if-changed=../assets/app.png");
    println!("cargo:rerun-if-changed=../target/release/inizioxlr.exe");
    // the version comes from the app itself, so the installer always shows what it installs
    let toml = std::fs::read_to_string("../Cargo.toml").unwrap();
    let ver = toml.lines().find_map(|l| l.strip_prefix("version = \"")).unwrap().trim_end_matches('"').to_string();
    println!("cargo:rustc-env=XLR_VER={ver}");
    embed_resource::compile("setup.rc", embed_resource::NONE).manifest_optional().unwrap();
}
