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
    embed_resource::compile("app.rc", embed_resource::NONE).manifest_optional().unwrap();
}
