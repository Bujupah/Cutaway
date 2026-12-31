fn main() {
    println!("cargo:rerun-if-changed=src/bridge/scene.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        cc::Build::new()
            .cargo_metadata(false)
            .file("src/bridge/scene.m")
            .flag("-fobjc-arc")
            .compile("cutaway_scene");
        // With an Android cdylib in this package, Cargo routes rustc-link-lib
        // to that library. The iOS executable needs the scene bridge directly.
        let out = std::env::var("OUT_DIR").unwrap();
        println!("cargo:rustc-link-arg-bin=Cutaway={out}/libcutaway_scene.a");
    }
}
