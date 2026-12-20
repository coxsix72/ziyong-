fn main() {
    slint_build::compile("ui/main.slint").expect("compile Aether 3D desktop UI");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN/lib");
    }
}
