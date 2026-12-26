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
    // يعرف كلام الإنسان من غيره (RNNoise 0.2، رخصة BSD). أوزانه في model.bin
    println!("cargo:rerun-if-changed=native/rnnoise");
    let mut b = cc::Build::new();
    for f in ["denoise", "rnn", "pitch", "kiss_fft", "celt_lpc", "nnet", "nnet_default", "parse_lpcnet_weights", "rnnoise_tables", "rnnoise_data"] {
        b.file(format!("native/rnnoise/{f}.c"));
    }
    // SSE2 موجودة في كل معالج 64، والمترجم ما يقول عنها لحاله
    b.include("native/rnnoise")
        .define("USE_WEIGHTS_FILE", None)
        .define("DISABLE_DEBUG_FLOAT", None)
        .define("RNNOISE_BUILD", None)
        .define("__SSE2__", None)
        .define("NDEBUG", None)
        .opt_level(3)
        .debug(false)
        .warnings(false)
        .compile("wxrn");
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
