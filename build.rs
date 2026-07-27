use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by Cargo"),
    );
    let themes_dir = manifest_dir.join("runtime").join("themes");
    println!("cargo:rerun-if-changed={}", themes_dir.display());

    let mut filenames = fs::read_dir(&themes_dir)
        .unwrap_or_else(|error| {
            panic!(
                "failed to read runtime theme directory '{}': {error}",
                themes_dir.display()
            )
        })
        .map(|entry| entry.expect("failed to read runtime theme directory entry"))
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file()
                || path.extension().and_then(|extension| extension.to_str()) != Some("toml")
            {
                return None;
            }
            Some(entry.file_name().into_string().unwrap_or_else(|_| {
                panic!(
                    "runtime theme filename is not valid UTF-8: '{}'",
                    path.display()
                )
            }))
        })
        .collect::<Vec<_>>();
    filenames.sort();

    let mut generated = String::from("const BUNDLED_THEMES: &[(&str, &str)] = &[\n");
    for filename in filenames {
        generated.push_str(&format!(
            "    ({filename:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/runtime/themes/\", {filename:?}))),\n"
        ));
    }
    generated.push_str("];\n");

    let output = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by Cargo"))
        .join("bundled_themes.rs");
    fs::write(&output, generated).unwrap_or_else(|error| {
        panic!(
            "failed to generate bundled theme registry '{}': {error}",
            output.display()
        )
    });
}
