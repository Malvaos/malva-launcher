use std::collections::HashMap;
use std::path::PathBuf;

// `@malva/...` in the .slint files is the Malva kit, vendored in vendor/malva-ui/slint.
fn main() {
    let mut libraries = HashMap::new();
    libraries.insert("malva".to_string(), PathBuf::from("vendor/malva-ui/slint"));
    let config = slint_build::CompilerConfiguration::new().with_library_paths(libraries);
    slint_build::compile_with_config("ui/launcher.slint", config)
        .expect("failed to compile ui/launcher.slint");
    println!("cargo:rerun-if-changed=vendor/malva-ui");
    println!("cargo:rerun-if-changed=ui");
}
