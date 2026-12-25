// Shared Windows builds open without a console window. Debug builds keep it for messages.
fn main() {
    let is = |key: &str, value: &str| std::env::var(key).is_ok_and(|v| v == value);
    if is("CARGO_CFG_TARGET_ENV", "msvc") && is("PROFILE", "release") {
        println!("cargo:rustc-link-arg-bins=/SUBSYSTEM:WINDOWS");
        println!("cargo:rustc-link-arg-bins=/ENTRY:mainCRTStartup");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
