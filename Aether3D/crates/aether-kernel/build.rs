fn main() {
    println!("cargo:rerun-if-changed=../../native/occt/CMakeLists.txt");
    println!("cargo:rerun-if-changed=../../native/occt/src/aether_occt.cpp");
    println!("cargo:rerun-if-changed=../../native/occt/include/aether_occt.h");
    if std::env::var_os("CARGO_FEATURE_OCCT").is_none() { return; }

    let target = std::env::var("TARGET").unwrap_or_default();
    let mut config = cmake::Config::new("../../native/occt");
    config.define("CMAKE_BUILD_TYPE", "Release");
    if let Ok(dir) = std::env::var("OpenCASCADE_DIR") {
        config.define("OpenCASCADE_DIR", dir);
    }
    if let Ok(prefix) = std::env::var("CMAKE_PREFIX_PATH") {
        config.define("CMAKE_PREFIX_PATH", prefix);
    }
    if target.contains("android") {
        let ndk = std::env::var("ANDROID_NDK_ROOT")
            .expect("ANDROID_NDK_ROOT is required for the Android OCCT build");
        config.define(
            "CMAKE_TOOLCHAIN_FILE",
            format!("{ndk}/build/cmake/android.toolchain.cmake"),
        );
        config.define("ANDROID_ABI", "arm64-v8a");
        config.define("ANDROID_PLATFORM", "android-26");
        config.define("ANDROID_STL", "c++_static");
    }
    let dst = config.build();
    println!("cargo:rustc-link-search=native={}/lib", dst.display());
    println!("cargo:rustc-link-lib=static=aether_occt_bridge");

    let metadata = dst.join("share/aether_occt_link.txt");
    let link_data = std::fs::read_to_string(&metadata)
        .unwrap_or_else(|e| panic!("Open CASCADE link metadata missing at {}: {e}", metadata.display()));
    for line in link_data.lines() {
        if let Some(value) = line.strip_prefix("DIR=") {
            if !value.is_empty() {
                println!("cargo:rustc-link-search=native={value}");
            }
        } else if let Some(value) = line.strip_prefix("LIB=") {
            if value.starts_with('/') || value.ends_with(".a") || value.ends_with(".so") {
                println!("cargo:rustc-link-arg={value}");
            } else if target.contains("android") {
                println!("cargo:rustc-link-lib=static={value}");
            } else {
                println!("cargo:rustc-link-lib=dylib={value}");
            }
        }
    }
    if target.contains("android") {
        println!("cargo:rustc-link-lib=static=c++_static");
    } else if target.contains("apple") {
        println!("cargo:rustc-link-lib=dylib=c++");
    } else {
        println!("cargo:rustc-link-lib=dylib=stdc++");
    }
    if target.contains("linux") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib");
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/x86_64-linux-gnu");
    }
}
