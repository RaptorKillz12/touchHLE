/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
use std::env;
use std::path::Path;

/*fn rerun_if_changed(path: &Path) {
    println!("cargo:rerun-if-changed={}", path.to_str().unwrap());
}*/
fn link_search(path: &Path) {
    println!("cargo:rustc-link-search=native={}", path.to_str().unwrap());
}
fn link_lib(lib: &str) {
    if cfg!(feature = "static") {
        println!("cargo:rustc-link-lib=static={lib}");
    } else {
        println!("cargo:rustc-link-lib=dylib={lib}");
    }
}

fn link_framework(framework: &str) {
    println!("cargo:rustc-link-lib=framework={framework}");
}

fn main() {
    let os = env::var("CARGO_CFG_TARGET_OS").expect("CARGO_CFG_TARGET_OS was not set");
    if cfg!(feature = "static") {
        let package_root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let workspace_root = package_root.join("../../..");

        let openal_source = workspace_root.join("vendor/openal-soft");

        // The pinned OpenAL header uses uint8_t without including its declaration.
        // Use the equivalent built-in unsigned byte type for this enum.
        let alu_header = openal_source.join("alc/alu.h");
        let alu_text =
            std::fs::read_to_string(&alu_header).expect("failed to read OpenAL alu.h");
        let patched_alu_text = alu_text.replace(
            "enum CompatFlags : uint8_t {",
            "enum CompatFlags : unsigned char {",
        );
        if patched_alu_text == alu_text
            && !alu_text.contains("enum CompatFlags : unsigned char {")
        {
            panic!("could not locate OpenAL CompatFlags declaration");
        }
        if patched_alu_text != alu_text {
            std::fs::write(&alu_header, patched_alu_text)
                .expect("failed to patch OpenAL alu.h");
        }

        let mut build = cmake::Config::new(&openal_source);

        // Prevent any out dir re-use for Android. For some reason, this causes
        // weird linker errors when cross-compiling on macOS.
        let out_dir = Path::new(&env::var("OUT_DIR").unwrap()).join(&os);
        if os.eq_ignore_ascii_case("android") {
            let _ = std::fs::remove_dir_all(&out_dir);
        }
        build.out_dir(out_dir);

        build.define("LIBTYPE", "STATIC");
        build.define("CMAKE_VERBOSE_MAKEFILE", "ON");

        // Explicitly select a modern C++ mode for OpenAL's compiler.
        if os.eq_ignore_ascii_case("windows") {
            build.cxxflag("/std:c++17");
        } else {
            build.cxxflag("-std=gnu++17");
        }

        // Don't build extras, we don't need them and they can encounter issues
        // when cross-compiling.
        build.define("ALSOFT_UTILS", "OFF");
        build.define("ALSOFT_NO_CONFIG_UTIL", "ON");
        build.define("ALSOFT_EXAMPLES", "OFF");

        let openal_soft_out = build.build();

        link_search(&openal_soft_out.join("lib"));
        // some Linux systems
        link_search(&openal_soft_out.join("lib64"));

        // Some dependencies of OpenAL Soft.
        if os.eq_ignore_ascii_case("linux") {
            // OpenAL on Linux depends on sndio, needs to be dynamically linked
            println!("cargo:rustc-link-lib=dylib=sndio");
        }
        if os.eq_ignore_ascii_case("android") {
            println!("cargo:rustc-link-lib=dylib=OpenSLES");
        }
        if os.eq_ignore_ascii_case("macos") {
            link_framework("AudioToolbox");
            link_framework("CoreAudio");
            link_framework("CoreFoundation");
        }
    }

    // see also src/audio/openal.rs
    link_lib(if os.eq_ignore_ascii_case("windows") {
        "OpenAL32"
    } else {
        "openal"
    });
    // rerun-if-changed seems to not work if pointed to a directory :(
    //rerun_if_changed(&workspace_root.join("vendor/openal-soft"));
}
