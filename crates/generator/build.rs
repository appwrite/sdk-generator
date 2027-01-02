//! Lists the templates in the crate, so a program that uses it needs no files.

use std::{
    env,
    error::Error,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

fn main() -> Result<(), Box<dyn Error>> {
    let root = fs::canonicalize(Path::new(&env::var("CARGO_MANIFEST_DIR")?).join("../../templates"))?;
    println!("cargo::rerun-if-changed={}", root.display());

    let mut paths = Vec::new();
    find(&root, &mut paths)?;
    let mut files = Vec::with_capacity(paths.len());
    for path in &paths {
        files.push((path.strip_prefix(&root)?.to_str().ok_or("A template has a name that is not UTF-8")?, path));
    }
    files.sort_unstable();

    let mut texts = String::new();
    let mut binaries = String::new();
    for (name, path) in files {
        if str::from_utf8(&fs::read(path)?).is_ok() {
            writeln!(texts, "({name:?}, include_str!({path:?})),")?;
        } else {
            writeln!(binaries, "({name:?}, include_bytes!({path:?})),")?;
        }
    }
    let source = format!(
        "static TEXTS: &[(&str, &str)] = &[\n{texts}];\nstatic BINARIES: &[(&str, &[u8])] = &[\n{binaries}];\n"
    );
    fs::write(Path::new(&env::var("OUT_DIR")?).join("templates.rs"), source)?;
    Ok(())
}

fn find(directory: &Path, paths: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            find(&entry.path(), paths)?;
        } else {
            paths.push(entry.path());
        }
    }
    Ok(())
}
