fn main() {
    println!("cargo:rerun-if-changed=src/bridge/scene.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        cc::Build::new()
            .file("src/bridge/scene.m")
            .flag("-fobjc-arc")
            .compile("cutaway_scene");
    }
}
