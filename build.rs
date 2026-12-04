// Packs the release notes into the app, so they can be shown after an update without a network.
use std::fmt::Write;

/// Plain base64 decoder (no crate): the condensed font is kept as text so it can live in the repo as a diff.
fn b64(s: &str) -> Vec<u8> {
    let (mut out, mut acc, mut bits) = (vec![], 0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

fn main() {
    // Barlow Condensed Bold (SIL OFL, see assets/fonts/OFL-BarlowCondensed.txt) for the Minimal Mono date
    println!("cargo:rerun-if-changed=assets/fonts/BarlowCondensed-Bold.ttf.b64");
    let font = std::fs::read_to_string("assets/fonts/BarlowCondensed-Bold.ttf.b64").unwrap();
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("BarlowCondensed-Bold.ttf"), b64(&font)).unwrap();
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("release-notes");
    println!("cargo:rerun-if-changed=release-notes");
    let mut files: Vec<_> = std::fs::read_dir(&dir).map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).collect()).unwrap_or_default();
    files.retain(|p| p.extension().is_some_and(|e| e == "md"));
    files.sort();
    let mut out = String::from("pub const NOTES: &[(&str, &str)] = &[\n");
    for f in files {
        let v = f.file_stem().unwrap().to_string_lossy().to_string();
        let _ = writeln!(out, "    ({v:?}, include_str!({:?})),", f.to_string_lossy());
    }
    out.push_str("];\n");
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("notes_gen.rs"), out).unwrap();
}
