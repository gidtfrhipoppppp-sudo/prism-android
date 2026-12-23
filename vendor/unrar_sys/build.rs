fn main() {
    // build.rs is compiled for the host, so cfg!(target_os) would describe the machine
    // running the build rather than the target; ask cargo for the target instead.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if cfg!(windows) {
        println!("cargo:rustc-flags=-lpowrprof");
        println!("cargo:rustc-link-lib=shell32");
        if cfg!(target_env = "gnu") {
            println!("cargo:rustc-link-lib=pthread");
        }
    } else if target_os != "android" {
        // Android's bionic libc includes pthread; there is no separate libpthread to link.
        println!("cargo:rustc-link-lib=pthread");
    }
    let files: Vec<String> = [
        "strlist",
        "strfn",
        "pathfn",
        "smallfn",
        "global",
        "file",
        "filefn",
        "filcreat",
        "archive",
        "arcread",
        "unicode",
        "system",
        #[cfg(windows)]
        "isnt",
        "crypt",
        "crc",
        "rawread",
        "encname",
        "match",
        "timefn",
        "rdwrfn",
        "consio",
        "options",
        "errhnd",
        "rarvm",
        "secpassword",
        "rijndael",
        "getbits",
        "sha1",
        "sha256",
        "blake2s",
        "hash",
        "extinfo",
        "extract",
        "volume",
        "list",
        "find",
        "unpack",
        "headers",
        "threadpool",
        "rs16",
        "cmddata",
        "ui",
        "filestr",
        "scantree",
        "dll",
        "qopen",
    ].iter().map(|&s| format!("vendor/unrar/{s}.cpp")).collect();
    let target = std::env::var("TARGET").unwrap_or_default();
    let mut build = cc::Build::new();
    build
        .cpp(true) // Switch to C++ library compilation.
        .opt_level(2)
        .std("c++14")
        // by default cc crate tries to link against dynamic stdlib, which causes problems on windows-gnu target
        .cpp_link_stdlib(None)
        .warnings(false)
        .extra_warnings(false)
        .flag_if_supported("-stdlib=libc++")
        .flag_if_supported("-fPIC")
        .flag_if_supported("-Wno-switch")
        .flag_if_supported("-Wno-parentheses")
        .flag_if_supported("-Wno-macro-redefined")
        .flag_if_supported("-Wno-dangling-else")
        .flag_if_supported("-Wno-logical-op-parentheses")
        .flag_if_supported("-Wno-unused-parameter")
        .flag_if_supported("-Wno-unused-variable")
        .flag_if_supported("-Wno-unused-function")
        .flag_if_supported("-Wno-missing-braces")
        .flag_if_supported("-Wno-unknown-pragmas")
        .flag_if_supported("-Wno-deprecated-declarations")
        .define("_FILE_OFFSET_BITS", Some("64"))
        .define("_LARGEFILE_SOURCE", None)
        .define("RAR_SMP", None)
        .define("RARDLL", None)
        .files(&files);

    // Android: bionic has no libstdc++, and unrar's C++ code needs the NDK's libc++.
    // Link it statically so the APK doesn't need to ship libc++_shared.so. Without
    // this the cdylib keeps undefined std::__ndk1 symbols and Android's linker
    // refuses to load it, crashing the app before any Rust code can run.
    let android_lib_dir = (target_os == "android")
        .then(|| android_cxx_lib_dir(&build, &target))
        .flatten();
    if let Some(dir) = &android_lib_dir {
        // Stage the archives in OUT_DIR instead of adding the NDK sysroot to the
        // linker search path: that directory also holds a static libc.a which
        // would shadow bionic's libc.so and clash with Rust's unwinder symbols.
        let out_dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
        for name in ["libc++_static.a", "libc++abi.a"] {
            std::fs::copy(dir.join(name), out_dir.join(name)).unwrap_or_else(|e| {
                panic!("failed to copy NDK {name} from {}: {e}", dir.display())
            });
        }
        println!("cargo:rustc-link-search=native={}", out_dir.display());
    }
    build.compile("libunrar.a");
    if android_lib_dir.is_some() {
        // After libunrar.a: libc++_static needs libc++abi for exception and RTTI support.
        println!("cargo:rustc-link-lib=static:-bundle=c++_static");
        println!("cargo:rustc-link-lib=static:-bundle=c++abi");
    } else if target_os == "android" {
        // Natively building on Android (e.g. Termux for local cargo check) has no NDK
        // sysroot. Cross builds for the APK must find the NDK runtime or fail loudly.
        let host = std::env::var("HOST").unwrap_or_default();
        assert_eq!(
            host, target,
            "Android NDK libc++ static libraries not found; expected libc++_static.a and \
             libc++abi.a under the NDK sysroot (is ANDROID_NDK_HOME set?)"
        );
    }
}

fn android_cxx_lib_dir(build: &cc::Build, target: &str) -> Option<std::path::PathBuf> {
    use std::path::{Path, PathBuf};

    // NDK sysroot directory names differ from the Rust target for 32-bit ARM.
    let ndk_triple = match target {
        "armv7-linux-androideabi" | "thumbv7neon-linux-androideabi" => "arm-linux-androideabi",
        other => other,
    };
    let has_runtime = |dir: &Path| {
        dir.join("libc++_static.a").is_file() && dir.join("libc++abi.a").is_file()
    };

    let mut candidates = Vec::new();
    if let Ok(compiler) = build.try_get_compiler() {
        let program = compiler.path();
        // toolchains/llvm/prebuilt/<host>/bin/<target><api>-clang -> sysroot/usr/lib/<triple>
        if let Some(prebuilt) = program.parent().and_then(Path::parent) {
            candidates.push(prebuilt.join("sysroot/usr/lib").join(ndk_triple));
        }
        // Ask the compiler itself where its sysroot's libc++ lives. Works even when
        // cc only knows the standalone wrapper by name and finds it on PATH.
        if let Ok(out) = std::process::Command::new(program)
            .arg("-print-file-name=libc++_static.a")
            .output()
        {
            let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
            if path.is_absolute() {
                if let Some(dir) = path.parent() {
                    candidates.push(dir.to_path_buf());
                }
            }
        }
    }
    let mut ndk_roots: Vec<PathBuf> = ["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT", "ANDROID_NDK", "NDK_HOME"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    if let Some(android_home) = std::env::var_os("ANDROID_HOME") {
        if let Ok(entries) = std::fs::read_dir(PathBuf::from(android_home).join("ndk")) {
            let mut versions: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            versions.sort();
            versions.reverse();
            ndk_roots.extend(versions);
        }
    }
    for ndk in ndk_roots {
        if let Ok(entries) = std::fs::read_dir(ndk.join("toolchains/llvm/prebuilt")) {
            for entry in entries.flatten() {
                candidates.push(entry.path().join("sysroot/usr/lib").join(ndk_triple));
            }
        }
    }
    candidates.into_iter().find(|dir| has_runtime(dir))
}
