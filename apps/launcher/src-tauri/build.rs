use std::error::Error;
use std::fmt::Write;
use std::path::Path;

fn main() -> Result<(), Box<dyn Error>> {
    companion()?;
    tauri_build::build();
    Ok(())
}

/// Puts the mods built from `companion-mod/` into the program: `companion/darkbot-<name>.jar`.
/// Without them the launcher works the same, only without the DarkBot menu in the game. A release
/// must not lack them: it is built with `DARKBOT_COMPANION=<names that have to be there>`.
fn companion() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=companion");
    println!("cargo:rerun-if-env-changed=DARKBOT_COMPANION");
    let dir = Path::new(&std::env::var("CARGO_MANIFEST_DIR")?).join("companion");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let file = entry?.file_name().to_string_lossy().into_owned();
        if let Some(name) = file.strip_prefix("darkbot-").and_then(|f| f.strip_suffix(".jar")) {
            found.push(name.to_string());
        }
    }
    found.sort();
    let wanted = std::env::var("DARKBOT_COMPANION").unwrap_or_default();
    if let Some(missing) = wanted.split_whitespace().find(|w| !found.iter().any(|f| f == w)) {
        return Err(format!("companion/darkbot-{missing}.jar fehlt").into());
    }
    let mut code = String::from("static JARS: &[Jar] = &[\n");
    for name in &found {
        let file = dir.join(format!("darkbot-{name}.jar"));
        println!("cargo:rerun-if-changed={}", file.display());
        writeln!(code, "    Jar {{ name: {name:?}, bytes: include_bytes!({:?}) }},", file.to_string_lossy())?;
    }
    code.push_str("];\n");
    std::fs::write(Path::new(&std::env::var("OUT_DIR")?).join("companion.rs"), code)?;
    Ok(())
}
