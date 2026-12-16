fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.ends_with("-android") {
        build_discord_plugin();
    }

    // Android tombstones can match a native frame to the exact private symbols.
    // This affects the final ELF only, not code generation or release optimization.
    if target.ends_with("-android") {
        println!("cargo:rustc-link-arg=-Wl,--build-id=sha1");
    }
}

fn build_discord_plugin() {
    use std::{env, path::PathBuf, process::Command};

    let target = env::var("TARGET").expect("Cargo provides the target triple");
    let target_env = target.replace('-', "_");
    let cxx = env::var(format!("CXX_{target_env}"))
        .or_else(|_| env::var("CXX"))
        .expect("Android Discord plugin requires the NDK C++ compiler");
    let sdk_library = PathBuf::from(
        env::var("HORIZON_DISCORD_SDK_LIB")
            .expect("Android build must extract libdiscord_partner_sdk.so from the AAR"),
    );
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let output = PathBuf::from(env::var("OUT_DIR").unwrap()).join("libhorizon_android_discord.so");
    let mut command = if cfg!(windows) && cxx.ends_with(".cmd") {
        let mut command = Command::new("cmd.exe");
        command.arg("/C").arg(cxx);
        command
    } else {
        Command::new(cxx)
    };
    let status = command
        .arg("-std=c++17")
        .arg("-fPIC")
        .arg("-shared")
        .arg("-static-libstdc++")
        .arg("-Wl,--no-undefined")
        .arg("-Wl,-soname,libhorizon_android_discord.so")
        .arg("-I")
        .arg(manifest.join("discord-sdk"))
        .arg(manifest.join("discord-sdk/bridge.cpp"))
        .arg("-L")
        .arg(sdk_library.parent().expect("SDK library has a parent"))
        .arg("-ldiscord_partner_sdk")
        .arg("-o")
        .arg(&output)
        .status()
        .expect("run Android NDK C++ compiler for Discord plugin");
    assert!(
        status.success(),
        "Android Discord plugin compilation failed"
    );

    if let Ok(destination) = env::var("HORIZON_ANDROID_DISCORD_OUTPUT") {
        let destination = PathBuf::from(destination);
        std::fs::create_dir_all(destination.parent().expect("plugin output has a parent"))
            .expect("create Android plugin output directory");
        std::fs::copy(output, destination).expect("copy Android Discord plugin");
    }
    println!("cargo:rerun-if-changed=discord-sdk/bridge.cpp");
    println!("cargo:rerun-if-changed=discord-sdk/include/discordpp.h");
    println!("cargo:rerun-if-changed={}", sdk_library.display());
    println!("cargo:rerun-if-env-changed=HORIZON_DISCORD_SDK_LIB");
}
