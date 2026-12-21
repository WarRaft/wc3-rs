//! `wc3 run` runs the game in this process, so the program is linked as
//! wc3-run is (its build.rs): the guest (Game.dll, 32-bit) in the low 4 GB,
//! which macOS keeps from a 64-bit program unless its __PAGEZERO is small
//! and its image above; the main thread's stack 64 MB, where the guest's
//! calls nest (Linux: `wc3_run::os::big_stack`).

fn main() {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    match (var("CARGO_CFG_TARGET_OS").as_str(), var("CARGO_CFG_TARGET_ARCH").as_str(), var("CARGO_CFG_TARGET_ENV").as_str()) {
        ("macos", "x86_64", _) => {
            for arg in ["-Wl,-pagezero_size,0x1000", "-Wl,-image_base,0x200000000", "-Wl,-no_pie", "-Wl,-stack_size,0x4000000"] {
                println!("cargo:rustc-link-arg-bins={arg}");
            }
        }
        ("windows", _, "msvc") => println!("cargo:rustc-link-arg-bins=/STACK:67108864"),
        ("windows", _, _) => println!("cargo:rustc-link-arg-bins=-Wl,--stack,67108864"),
        _ => {}
    }
}
