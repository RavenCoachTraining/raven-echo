fn main() {
    #[cfg(target_os = "macos")]
    link_apple_clang_rt();

    tauri_build::build();
}

#[cfg(target_os = "macos")]
fn link_apple_clang_rt() {
    if let Ok(output) = std::process::Command::new("clang")
        .arg("--print-resource-dir")
        .output()
    {
        if output.status.success() {
            let resource_dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let darwin_lib = std::path::PathBuf::from(resource_dir)
                .join("lib")
                .join("darwin");
            if darwin_lib.join("libclang_rt.osx.a").exists() {
                println!("cargo:rustc-link-search=native={}", darwin_lib.display());
                println!("cargo:rustc-link-lib=static=clang_rt.osx");
            }
        }
    }
}
