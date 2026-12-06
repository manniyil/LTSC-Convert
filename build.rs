use std::{env, fs, path::Path};

// Reads the IoTEnterpriseS .xrm-ms license files from assets/IoTEnterpriseS
// (not tracked in git - see README) and generates the embedded table.
fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    let dir = Path::new(&manifest).join("assets").join("IoTEnterpriseS");
    let out = env::var("OUT_DIR").unwrap();
    let dest = Path::new(&out).join("licenses_gen.rs");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut entries: Vec<(String, String)> = Vec::new();
    if dir.is_dir() {
        let mut names: Vec<_> = fs::read_dir(&dir).unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".xrm-ms"))
            .collect();
        names.sort();
        for n in names {
            entries.push((n.clone(), dir.join(&n).to_string_lossy().replace('\\', "/")));
        }
    }
    assert!(entries.len() == 20,
        "expected 20 .xrm-ms files in assets/IoTEnterpriseS (see README.md), found {}", entries.len());
    let mut s = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for (name, path) in &entries {
        s.push_str(&format!("    (\"{}\", include_bytes!(\"{}\")),\n", name, path));
    }
    s.push_str("];\n");
    fs::write(&dest, s).unwrap();
}
