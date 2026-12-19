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

        // Ensure the pinned OpenAL sources use a declared uint8_t type.
        for relative_path in ["alc/alu.h", "core/uhjfilter.h"] {
            let header = openal_source.join(relative_path);
            let contents =
                std::fs::read_to_string(&header).expect("failed to read OpenAL header");
            if !contents.contains("#include <stdint.h>") {
                let updated = contents.replacen(
                    "#define ALU_H",
                    "#define ALU_H\n\n#include <stdint.h>",
                    1,
                );
                let updated = if relative_path == "core/uhjfilter.h" {
                    contents.replacen(
                        "#define CORE_UHJFILTER_H",
                        "#define CORE_UHJFILTER_H\n\n#include <stdint.h>",
                        1,
                    )
                } else {
                    updated
                };
                std::fs::write(&header, updated).expect("failed to patch OpenAL header");
            }
        }

        // Override the C++ standard selected by this older OpenAL revision.
        let cmake_lists = openal_source.join("CMakeLists.txt");
        let cmake_text =
            std::fs::read_to_string(&cmake_lists).expect("failed to read OpenAL CMakeLists.txt");
        let updated_cmake_text =
            cmake_text.replace("set(CMAKE_CXX_STANDARD 14)", "set(CMAKE_CXX_STANDARD 17)");
        if !updated_cmake_text.contains("set(CMAKE_CXX_STANDARD 17)") {
            panic!("could not set OpenAL C++ standard");
        }
        if updated_cmake_text != cmake_text {
            std::fs::write(&cmake_lists, updated_cmake_text)
                .expect("failed to update OpenAL CMakeLists.txt");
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
