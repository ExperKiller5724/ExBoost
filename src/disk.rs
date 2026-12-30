use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct LargeFileEntry {
    pub path: PathBuf,
    pub name: String,
    pub size_bytes: u64,
}

fn walk_collect(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<LargeFileEntry>) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_file() {
            if meta.len() >= 10 * 1024 * 1024 {
                out.push(LargeFileEntry {
                    name: p.file_name().unwrap_or_default().to_string_lossy().to_string(),
                    path: p,
                    size_bytes: meta.len(),
                });
            }
        } else if meta.is_dir() {
            let fname = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            if matches!(fname.as_str(), "windows" | "$recycle.bin" | "system volume information") {
                continue;
            }
            walk_collect(&p, depth + 1, max_depth, out);
        }
    }
}

pub fn find_largest_files(root: &Path, top_n: usize) -> Vec<LargeFileEntry> {
    let mut entries = Vec::new();
    walk_collect(root, 0, 8, &mut entries);
    entries.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    entries.truncate(top_n);
    entries
}
