fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=native/fx.cpp");
    // مكتبة تغيير طبقة الصوت (Signalsmith Stretch، رخصة MIT)
    cc::Build::new()
        .cpp(true)
        .file("native/fx.cpp")
        .include("native")
        .define("NDEBUG", None)
        .flag_if_supported("/std:c++17")
        .flag_if_supported("/EHsc")
        .flag_if_supported("/fp:fast")
        .opt_level(3)
        .debug(false)
        .warnings(false)
        .compile("wxfx");
    resources("app.rc", env!("CARGO_PKG_VERSION"), "assets");
}

/// the version in the exe's properties is always the one in Cargo.toml
fn resources(rc: &str, ver: &str, assets: &str) {
    let at = std::path::absolute(assets).unwrap().display().to_string().replace('\\', "/");
    let t = std::fs::read_to_string(rc).unwrap().replace("@N", &format!("{},0", ver.replace('.', ","))).replace("@V", ver).replace("@A", &at);
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join(rc);
    std::fs::write(&out, t).unwrap();
    embed_resource::compile(&out, embed_resource::NONE).manifest_optional().unwrap();
}
