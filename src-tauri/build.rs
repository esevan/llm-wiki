use std::{env, fs, path::PathBuf};

fn main() {
    // Embed all built-in definitions in the binary. Runtime paths and application
    // bundle layout never determine which executable instruction is used.
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../agents");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut agent_dirs: Vec<_> = fs::read_dir(&root)
        .expect("read agents directory")
        .map(|item| item.expect("read agent entry").path())
        .filter(|path| path.is_dir())
        .collect();
    agent_dirs.sort();
    let mut data = String::from("const BUILTIN_AGENTS: &[(&str, &str, Option<&str>)] = &[\n");
    for path in agent_dirs {
        let id = path.file_name().unwrap().to_str().unwrap();
        let metadata = path.join("agent.yaml");
        let prompt = path.join("AGENT.md");
        assert!(metadata.is_file(), "incomplete agent {id}");
        println!("cargo:rerun-if-changed={}", metadata.display());
        let source = if prompt.is_file() {
            println!("cargo:rerun-if-changed={}", prompt.display());
            format!("Some(include_str!({prompt:?}))")
        } else {
            "None".to_owned()
        };
        data.push_str(&format!(
            "({id:?}, include_str!({metadata:?}), {source}),\n"
        ));
    }
    data.push_str("];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("agent_assets.rs"),
        data,
    )
    .expect("write embedded agent asset manifest");
    // Package profile source files with the same immutable embedding strategy.
    // The import registry is resolved from these embedded relative names, not
    // from an installed app's working directory or source checkout.
    let profile_root = root.parent().unwrap().join("profiles");
    println!("cargo:rerun-if-changed={}", profile_root.display());
    let mut profile_files: Vec<_> = fs::read_dir(&profile_root)
        .expect("read profiles directory")
        .map(|item| item.expect("read profile entry").path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "conf"))
        .collect();
    profile_files.sort();
    let mut profiles = String::from("const BUILTIN_PROFILES: &[(&str, &str)] = &[\n");
    for path in profile_files {
        let name = format!("profiles/{}", path.file_name().unwrap().to_str().unwrap());
        println!("cargo:rerun-if-changed={}", path.display());
        profiles.push_str(&format!("({name:?}, include_str!({path:?})),\n"));
    }
    profiles.push_str("];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("profile_assets.rs"),
        profiles,
    )
    .expect("write embedded profile asset manifest");
    tauri_build::build()
}
