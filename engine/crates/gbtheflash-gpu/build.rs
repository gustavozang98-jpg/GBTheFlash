//! Compiles D3D12 Memory Allocator and the layer's two C functions over it (`d3d12ma/`), for
//! `src/texheap.rs`. Only a Windows target has D3D12.

fn main() {
    // Opt-in for isolated GPU tests. The test executable needs the same
    // Agility exports as the application and D3D12/ beside the executable.
    println!("cargo:rerun-if-env-changed=GBTHEFLASH_TEST_AGILITY");
    println!("cargo:rerun-if-env-changed=GBTHEFLASH_TEST_AGILITY_DIR");
    println!("cargo:rustc-check-cfg=cfg(gbtheflash_test_agility)");
    if std::env::var("GBTHEFLASH_TEST_AGILITY").as_deref() == Ok("1")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo:rustc-cfg=gbtheflash_test_agility");
        println!("cargo:rustc-link-arg=/EXPORT:D3D12SDKVersion,DATA");
        println!("cargo:rustc-link-arg=/EXPORT:D3D12SDKPath,DATA");
        stage_test_agility();
    }
    println!("cargo:rerun-if-changed=d3d12ma");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        // Avoid MSVC 17.10+ constexpr std::mutex ABI break (0xc0000005 in MSVCP140.dll!_Mtx_lock
        // on machines with Visual C++ Redistributable < 14.40).
        .define("_DISABLE_CONSTEXPR_MUTEX_CONSTRUCTOR", None)
        .include("d3d12ma")
        .file("d3d12ma/D3D12MemAlloc.cpp")
        .file("d3d12ma/shim.cpp")
        .warnings(false);
    // The shim catches what its counts throw (`d3d12ma/shim.cpp`); without
    // `/EHsc` MSVC catches it but runs no destructor on the way, so a lock
    // taken by a guard stays taken. GCC and Clang unwind by default.
    // (LarpCity PR #5691.)
    if build.get_compiler().is_like_msvc() {
        build.flag("/EHsc");
    }
    build.compile("gbtheflash_d3d12ma");
    // Keep MSVC's SEH in plain C, separate from the C++ shim's /EHsc.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
        && std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64")
    {
        cc::Build::new().file("d3d12ma/seh_guard.c").compile("gbtheflash_seh_guard");
    }
    // MinGW needs libuuid.a for D3D12MA's IID_IUnknown (PR #356).
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        println!("cargo:rustc-link-lib=uuid");
    }
}

/// Stage only the two expected SDK files beside Cargo's test executables.
/// Never replace an existing file with different contents.
fn stage_test_agility() {
    use std::io::Write;
    use std::path::PathBuf;

    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let source = std::env::var_os("GBTHEFLASH_TEST_AGILITY_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("../../../bin/D3D12"));
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let build = out.ancestors().find(|p| p.file_name().is_some_and(|n| n == "build"))
        .expect("Cargo build directory");
    let profile = build.parent().expect("Cargo profile directory");
    let destination = profile.join("deps/D3D12");
    std::fs::create_dir_all(&destination).expect("create test SDK directory");
    for name in ["D3D12Core.dll", "d3d12SDKLayers.dll"] {
        let from = source.join(name);
        let to = destination.join(name);
        println!("cargo:rerun-if-changed={}", from.display());
        let bytes = std::fs::read(&from).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&to) {
            Ok(mut file) => file.write_all(&bytes).unwrap_or_else(|e| panic!("{}: {e}", to.display())),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let existing = std::fs::read(&to).expect("read existing test SDK file");
                assert!(existing == bytes, "{} differs from SDK source; move it aside before retrying", to.display());
            }
            Err(e) => panic!("{}: {e}", to.display()),
        }
    }
}
