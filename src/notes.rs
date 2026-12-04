//! Patch notes that ship inside the app.

include!(concat!(env!("OUT_DIR"), "/notes_gen.rs"));

fn parts(v: &str) -> Vec<u64> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// Notes of every version after `seen` up to and including `now`, newest first, as plain lines.
pub fn since(seen: &str, now: &str) -> Vec<(String, Vec<String>)> {
    let mut v: Vec<(String, Vec<String>)> = NOTES
        .iter()
        .filter(|(ver, _)| parts(ver) <= parts(now) && (seen.is_empty() || parts(ver) > parts(seen)))
        .map(|(ver, text)| (ver.to_string(), plain(text).into_iter().skip(1).collect()))
        .filter(|(_, lines): &(String, Vec<String>)| !lines.is_empty())
        .collect();
    v.sort_by(|a, b| parts(&b.0).cmp(&parts(&a.0)));
    v
}

/// Release notes as plain lines: no # or ** marks, bullets as dots.
pub fn plain(md: &str) -> Vec<String> {
    md.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(|l| {
            let l = l.trim_start_matches('#').trim_start();
            let l = if let Some(r) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) { format!("• {r}") } else { l.to_string() };
            l.replace("**", "").replace('`', "")
        })
        .collect()
}
