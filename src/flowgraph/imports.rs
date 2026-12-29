use std::collections::HashSet;
use std::path::Path;

pub(super) fn resolve_import_target(
    from_id: &str,
    import_raw: &str,
    known_ids: &HashSet<String>,
) -> Option<String> {
    let from_dir = Path::new(from_id).parent().unwrap_or_else(|| Path::new(""));
    let candidates: Vec<String> = if let Some(rest) = import_raw.strip_prefix("mod::") {
        let base = if from_dir.as_os_str().is_empty() {
            rest.to_string()
        } else {
            format!("{}/{}", from_dir.to_string_lossy(), rest)
        };
        vec![format!("{}.rs", base), format!("{}/mod.rs", base)]
    } else if let Some(rest) = import_raw.strip_prefix("crate::") {
        let segs: Vec<&str> = rest.split("::").collect();
        let mut cands = Vec::new();
        for len in (1..=segs.len()).rev() {
            let p = segs[..len].join("/");
            cands.push(format!("src/{}.rs", p));
            cands.push(format!("src/{}/mod.rs", p));
        }
        cands
    } else if let Some(rest) = import_raw.strip_prefix("super::") {
        let parent = from_dir.parent().unwrap_or_else(|| Path::new(""));
        let segs: Vec<&str> = rest.split("::").collect();
        let mut cands = Vec::new();
        for len in (1..=segs.len()).rev() {
            let p = segs[..len].join("/");
            let joined = if parent.as_os_str().is_empty() {
                p
            } else {
                format!("{}/{}", parent.to_string_lossy(), p)
            };
            cands.push(format!("{}.rs", joined));
            cands.push(format!("{}/mod.rs", joined));
        }
        cands
    } else if import_raw.starts_with('.') {
        let rel = import_raw.trim_start_matches("./");
        let base = if from_dir.as_os_str().is_empty() {
            rel.replace('.', "/")
        } else {
            let mut dir = from_dir.to_path_buf();
            let mut rem = import_raw;
            while let Some(r) = rem.strip_prefix("../") {
                dir.pop();
                rem = r;
            }
            let r = rem.trim_start_matches("./");
            if dir.as_os_str().is_empty() {
                r.to_string()
            } else {
                format!("{}/{}", dir.to_string_lossy(), r)
            }
        };
        vec![
            base.clone(),
            format!("{}.py", base),
            format!("{}.ts", base),
            format!("{}.tsx", base),
            format!("{}.js", base),
            format!("{}.jsx", base),
            format!("{}/index.ts", base),
            format!("{}/index.js", base),
        ]
    } else {
        let path_like = import_raw.replace('.', "/");
        vec![
            format!("{}.py", path_like),
            format!("{}/__init__.py", path_like),
        ]
    };

    candidates
        .into_iter()
        .find(|c| c != from_id && known_ids.contains(c))
}
