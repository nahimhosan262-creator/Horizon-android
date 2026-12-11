fn main() {
    let manifest = std::path::PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").unwrap()
    );
    let sdk = manifest.join("discord-sdk");
    cc::Build::new()
        .cpp(true)
        .file(sdk.join("bridge.cpp"))
        .include(sdk.join("include"))
        .flag_if_supported("-std=c++17")
        .compile("horizon_discord_bridge");

    println!("cargo:rustc-link-search=native={}", sdk.join("lib").display());
    println!("cargo:rustc-link-lib=dylib=discord_partner_sdk");
    println!("cargo:rerun-if-changed={}", sdk.join("bridge.cpp").display());
    println!("cargo:rerun-if-changed={}", sdk.join("include/discordpp.h").display());

    // Android tombstones can match a native frame to the exact private symbols.
    // This affects the final ELF only, not code generation or release optimization.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-arg=-Wl,--build-id=sha1");
    }
}
