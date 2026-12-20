use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=../../native/occt/CMakeLists.txt");
    println!("cargo:rerun-if-changed=../../native/occt/src/aether_occt.cpp");
    println!("cargo:rerun-if-changed=../../native/occt/include/aether_occt.h");
    println!("cargo:rerun-if-env-changed=OpenCASCADE_DIR");
    println!("cargo:rerun-if-env-changed=CMAKE_PREFIX_PATH");
    println!("cargo:rerun-if-env-changed=AETHER_OCCT_LIBRARY_DIR");
    println!("cargo:rerun-if-env-changed=AETHER_OCCT_EXPECT_TKDE");
    println!("cargo:rerun-if-env-changed=AETHER_ANDROID_CXX_LIB_DIR");
    if std::env::var_os("CARGO_FEATURE_OCCT").is_none() {
        return;
    }

    let target = std::env::var("TARGET").unwrap_or_default();
    let mut config = cmake::Config::new("../../native/occt");
    config.define("CMAKE_BUILD_TYPE", "Release");
    if let Ok(dir) = std::env::var("OpenCASCADE_DIR") {
        config.define("OpenCASCADE_DIR", dir);
    }
    if let Ok(prefix) = std::env::var("CMAKE_PREFIX_PATH") {
        config.define("CMAKE_PREFIX_PATH", prefix);
    }
    if let Ok(dir) = std::env::var("AETHER_OCCT_LIBRARY_DIR") {
        let library_dir = Path::new(&dir);
        if !library_dir.is_dir() {
            panic!("AETHER_OCCT_LIBRARY_DIR does not exist: {}", library_dir.display());
        }
        if target.contains("android") {
            for toolkit in ["libTKDESTEP.a", "libTKDE.a"] {
                let library = library_dir.join(toolkit);
                if !library.is_file() {
                    panic!("Required Android OCCT toolkit is missing: {}", library.display());
                }
            }
        }
        config.define("AETHER_OCCT_LIBRARY_DIR", &dir);
    }
    if std::env::var_os("AETHER_OCCT_EXPECT_TKDE").is_some() {
        config.define("AETHER_OCCT_EXPECT_TKDE", "ON");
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

        // Rust's native linker does not inherit the C++ runtime search paths
        // configured internally by the Android CMake toolchain. Resolve and
        // validate the NDK ARM64 libc++ archive, then pass its directory to rustc.
        let cxx_lib_dir = if let Ok(dir) = std::env::var("AETHER_ANDROID_CXX_LIB_DIR") {
            Path::new(&dir).to_path_buf()
        } else {
            let prebuilt = Path::new(&ndk).join("toolchains/llvm/prebuilt");
            std::fs::read_dir(&prebuilt)
                .unwrap_or_else(|e| panic!("Cannot inspect Android NDK toolchains at {}: {e}", prebuilt.display()))
                .filter_map(Result::ok)
                .map(|entry| entry.path().join("sysroot/usr/lib/aarch64-linux-android"))
                .find(|dir| dir.join("libc++_static.a").is_file())
                .unwrap_or_else(|| panic!(
                    "Android NDK ARM64 libc++_static.a not found under {}",
                    prebuilt.display()
                ))
        };
        let cxx_archive = cxx_lib_dir.join("libc++_static.a");
        if !cxx_archive.is_file() {
            panic!("Android C++ static runtime archive is missing: {}", cxx_archive.display());
        }
        println!("cargo:rustc-link-search=native={}", cxx_lib_dir.display());
        println!("cargo:warning=Using Android ARM64 C++ runtime: {}", cxx_archive.display());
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
            let path = Path::new(value);
            if path.is_absolute() {
                if let Some(parent) = path.parent() {
                    println!("cargo:rustc-link-search=native={}", parent.display());
                }
                let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or(value);
                let (kind, name) = if let Some(stem) = filename.strip_prefix("lib") {
                    if let Some(end) = stem.find(".so") {
                        ("dylib", &stem[..end])
                    } else if let Some(name) = stem.strip_suffix(".a") {
                        ("static", name)
                    } else if let Some(name) = stem.strip_suffix(".dylib") {
                        ("dylib", name)
                    } else {
                        ("dylib", stem)
                    }
                } else {
                    ("dylib", filename)
                };
                println!("cargo:rustc-link-lib={kind}={name}");
            } else if target.contains("android") {
                println!("cargo:rustc-link-lib=static={value}");
            } else {
                println!("cargo:rustc-link-lib=dylib={value}");
            }
        }
    }

    if target.contains("android") {
        println!("cargo:rustc-link-lib=static=c++_static");
        println!("cargo:rustc-link-lib=dylib=z");
        println!("cargo:rustc-link-lib=dylib=dl");
        println!("cargo:rustc-link-lib=dylib=log");
        println!("cargo:rustc-link-lib=dylib=android");
        println!("cargo:rustc-link-lib=dylib=m");
    } else if target.contains("apple") {
        println!("cargo:rustc-link-lib=dylib=c++");
    } else {
        println!("cargo:rustc-link-lib=dylib=stdc++");
    }
}
