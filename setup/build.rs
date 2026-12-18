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
    resources("setup.rc", &ver, "../assets");
}

/// the version in the exe's properties is always the one in Cargo.toml
fn resources(rc: &str, ver: &str, assets: &str) {
    let at = std::path::absolute(assets).unwrap().display().to_string().replace('\\', "/");
    let t = std::fs::read_to_string(rc).unwrap().replace("@N", &format!("{},0", ver.replace('.', ","))).replace("@V", ver).replace("@A", &at);
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join(rc);
    std::fs::write(&out, t).unwrap();
    embed_resource::compile(&out, embed_resource::NONE).manifest_optional().unwrap();
}
