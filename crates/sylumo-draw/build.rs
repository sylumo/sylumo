fn main() {
    println!("cargo:rerun-if-env-changed=SYLUMO_FREETYPE_ANDROID");
    println!("cargo:rerun-if-env-changed=SYLUMO_FREETYPE_IOS");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os == "android" || os == "ios" {
        if let Ok(dir) = std::env::var("SYLUMO_FREETYPE_ANDROID") {
            println!("cargo:rustc-link-search=native={dir}");
            println!("cargo:rustc-link-lib=static=freetype");
        } else if let Ok(dir) = std::env::var("SYLUMO_FREETYPE_IOS") {
            println!("cargo:rustc-link-search=native={dir}");
            println!("cargo:rustc-link-lib=static=freetype");
        }
    }
}
