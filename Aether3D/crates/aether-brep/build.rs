fn main() {
    println!("cargo:rerun-if-changed=../../native/occt/CMakeLists.txt");
    println!("cargo:rerun-if-changed=../../native/occt/src/aether_occt.cpp");
    println!("cargo:rerun-if-changed=../../native/occt/include/aether_occt.h");
    if std::env::var_os("CARGO_FEATURE_OCCT").is_some() {
        let destination = cmake::Config::new("../../native/occt")
            .profile("Release")
            .build();
        let library_dir = destination.join("lib");
        println!("cargo:rustc-link-search=native={}", library_dir.display());
        println!("cargo:rustc-link-lib=dylib=aether_occt_bridge");
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", library_dir.display());
        }
        println!("cargo:rustc-env=AETHER_OCCT_BUILD_LIB_DIR={}", library_dir.display());
    }
}
