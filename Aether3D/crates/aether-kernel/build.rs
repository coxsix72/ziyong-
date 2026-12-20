fn main() {
    println!("cargo:rerun-if-changed=../../native/occt/CMakeLists.txt");
    println!("cargo:rerun-if-changed=../../native/occt/src/aether_occt.cpp");
    println!("cargo:rerun-if-changed=../../native/occt/include/aether_occt.h");
    if std::env::var_os("CARGO_FEATURE_OCCT").is_none() { return; }
    let dst = cmake::Config::new("../../native/occt")
        .define("CMAKE_BUILD_TYPE", "Release")
        .build();
    println!("cargo:rustc-link-search=native={}/lib", dst.display());
    println!("cargo:rustc-link-lib=static=aether_occt_bridge");
    let metadata = dst.join("share/aether_occt_link.txt");
    let text = std::fs::read_to_string(&metadata)
        .unwrap_or_else(|e| panic!("Open CASCADE link metadata missing at {}: {e}", metadata.display()));
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("DIR=") {
            println!("cargo:rustc-link-search=native={value}");
        } else if let Some(value) = line.strip_prefix("LIB=") {
            if value.starts_with('/') || value.ends_with(".a") || value.ends_with(".so") {
                println!("cargo:rustc-link-arg={value}");
            } else {
                println!("cargo:rustc-link-lib=dylib={value}");
            }
        }
    }
    let target=std::env::var("TARGET").unwrap_or_default();\n    if target.contains("android"){println!("cargo:rustc-link-lib=static=c++_static");}\n    else if target.contains("apple"){println!("cargo:rustc-link-lib=dylib=c++");}\n    else {println!("cargo:rustc-link-lib=dylib=stdc++");}\n    if cfg!(target_os = "linux") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib");
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/x86_64-linux-gnu");
    }
}
