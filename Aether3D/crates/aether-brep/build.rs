fn main() {
    println!("cargo:rerun-if-changed=../../native/occt/CMakeLists.txt");
    println!("cargo:rerun-if-changed=../../native/occt/src/aether_occt.cpp");
    println!("cargo:rerun-if-changed=../../native/occt/include/aether_occt.h");
    if std::env::var_os("CARGO_FEATURE_OCCT").is_none() {
        return;
    }

    let target = std::env::var("TARGET").unwrap_or_default();
    let mut config = cmake::Config::new("../../native/occt");
    config.profile("Release");

    if target.contains("android") {
        let ndk = std::env::var("ANDROID_NDK_ROOT")
            .expect("ANDROID_NDK_ROOT must be set for Android OCCT builds");
        let prefix = std::env::var("AETHER_OCCT_ANDROID_PREFIX")
            .expect("AETHER_OCCT_ANDROID_PREFIX must point to the cross-compiled OCCT SDK");
        config
            .define("CMAKE_TOOLCHAIN_FILE", format!("{ndk}/build/cmake/android.toolchain.cmake"))
            .define("ANDROID_ABI", "arm64-v8a")
            .define("ANDROID_PLATFORM", "android-26")
            .define("ANDROID_STL", "c++_shared")
            .define("ANDROID_NDK", &ndk)
            .define("OpenCASCADE_DIR", std::env::var("OpenCASCADE_DIR").unwrap_or_else(|_| format!("{prefix}/lib/cmake/opencascade")))
            .define("CMAKE_PREFIX_PATH", &prefix);
    }

    let destination = config.build();
    let library_dir = destination.join("lib");
    println!("cargo:rustc-link-search=native={}", library_dir.display());
    println!("cargo:rustc-link-lib=dylib=aether_occt_bridge");
    println!("cargo:rustc-env=AETHER_OCCT_BUILD_LIB_DIR={}", library_dir.display());

    if target.contains("linux") && !target.contains("android") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", library_dir.display());
    }

    if target.contains("android") {
        let runtime_root = std::env::var("CARGO_APK2_RUNTIME_LIBS_DIR")
            .expect("cargo-apk2 must provide CARGO_APK2_RUNTIME_LIBS_DIR");
        let abi_dir = std::path::Path::new(&runtime_root).join("arm64-v8a");
        std::fs::create_dir_all(&abi_dir).expect("create Android runtime library folder");
        let bridge = library_dir.join("libaether_occt_bridge.so");
        std::fs::copy(&bridge, abi_dir.join("libaether_occt_bridge.so"))
            .expect("bundle Aether OCCT bridge into Android APK runtime libraries");

        let ndk = std::env::var("ANDROID_NDK_ROOT").expect("Android NDK");
        let cxx_runtime = std::path::Path::new(&ndk).join("toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so");
        std::fs::copy(&cxx_runtime, abi_dir.join("libc++_shared.so")).expect("bundle Android C++ runtime");

        let prefix = std::env::var("AETHER_OCCT_ANDROID_PREFIX").expect("OCCT prefix");
        let occt_lib_dir = std::path::Path::new(&prefix).join("lib");
        for entry in std::fs::read_dir(&occt_lib_dir).expect("read OCCT Android libraries") {
            let entry = entry.expect("OCCT library directory entry");
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if name.starts_with("libTK") && name.ends_with(".so") {
                std::fs::copy(&path, abi_dir.join(name))
                    .unwrap_or_else(|e| panic!("bundle {name}: {e}"));
            }
        }
    }
}
