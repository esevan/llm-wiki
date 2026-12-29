use std::{env, fs, path::PathBuf};

fn main() {
    // Embed all built-in definitions in the binary. Runtime paths and application
    // bundle layout never determine which executable instruction is used.
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../agents");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut agent_dirs: Vec<_> = fs::read_dir(&root)
        .expect("read agents directory")
        .map(|item| item.expect("read agent entry").path())
        .filter(|path| path.is_dir() && path.file_name().unwrap() != "_policies")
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
    data.push_str("];\nconst BUILTIN_POLICIES: &[(&str, &str)] = &[\n");
    let mut policies: Vec<_> = fs::read_dir(root.join("_policies"))
        .expect("read shared agent policies")
        .map(|item| item.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    policies.sort();
    for path in policies {
        let id = path.file_stem().unwrap().to_str().unwrap();
        println!("cargo:rerun-if-changed={}", path.display());
        data.push_str(&format!("({id:?}, include_str!({path:?})),\n"));
    }
    data.push_str("];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("agent_assets.rs"),
        data,
    )
    .expect("write embedded agent asset manifest");
    tauri_build::build()
}
