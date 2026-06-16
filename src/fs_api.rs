use anyhow::{Context, Result, anyhow};
use serde::Serialize;
use std::fs;
use std::path::{Component, Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileContent {
    pub path: String,
    pub content: String,
    pub encoding: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub path: String,
    pub line: usize,
    pub preview: String,
}

pub fn resolve_path(root: impl AsRef<Path>, relative: Option<&str>) -> Result<PathBuf> {
    let root = root.as_ref();
    let mut path = root.to_path_buf();
    if let Some(relative) = relative {
        for component in Path::new(relative).components() {
            match component {
                Component::Normal(part) => path.push(part),
                Component::CurDir => {}
                Component::ParentDir => return Err(anyhow!("parent traversal is not allowed")),
                Component::RootDir | Component::Prefix(_) => {
                    return Err(anyhow!("absolute paths are not allowed here"));
                }
            }
        }
    }
    Ok(path)
}

pub fn list(path: impl AsRef<Path>) -> Result<Vec<FileEntry>> {
    let path = path.as_ref();
    let mut entries = Vec::new();
    for entry in fs::read_dir(path).with_context(|| format!("failed to list {}", path.display()))? {
        let entry = entry?;
        let metadata = entry.metadata()?;
        let kind = if metadata.is_dir() {
            "directory"
        } else if metadata.is_file() {
            "file"
        } else {
            "other"
        };
        entries.push(FileEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            path: entry.path().to_string_lossy().into_owned(),
            kind: kind.to_string(),
            size: metadata.is_file().then_some(metadata.len()),
        });
    }
    entries.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(entries)
}

pub fn read_or_list(path: impl AsRef<Path>) -> Result<serde_json::Value> {
    let path = path.as_ref();
    if path.is_dir() {
        Ok(serde_json::json!({ "items": list(path)? }))
    } else {
        let content = fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        Ok(serde_json::json!(FileContent {
            path: path.to_string_lossy().into_owned(),
            content,
            encoding: "utf-8".to_string(),
        }))
    }
}

pub fn write_file(path: impl AsRef<Path>, content: &str) -> Result<FileContent> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::write(path, content).with_context(|| format!("failed to write {}", path.display()))?;
    Ok(FileContent {
        path: path.to_string_lossy().into_owned(),
        content: content.to_string(),
        encoding: "utf-8".to_string(),
    })
}

pub fn edit_file(path: impl AsRef<Path>, find: &str, replace: &str) -> Result<FileContent> {
    let path = path.as_ref();
    let content =
        fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))?;
    if !content.contains(find) {
        return Err(anyhow!("pattern not found in {}", path.display()));
    }
    write_file(path, &content.replace(find, replace))
}

pub fn delete_path(path: impl AsRef<Path>) -> Result<()> {
    let path = path.as_ref();
    if path.is_dir() {
        fs::remove_dir_all(path).with_context(|| format!("failed to delete {}", path.display()))?;
    } else {
        fs::remove_file(path).with_context(|| format!("failed to delete {}", path.display()))?;
    }
    Ok(())
}

pub fn search(root: impl AsRef<Path>, query: &str) -> Result<Vec<SearchHit>> {
    let root = root.as_ref();
    let needle = query.to_ascii_lowercase();
    let mut hits = Vec::new();
    for entry in WalkDir::new(root)
        .into_iter()
        .filter_entry(|entry| !is_ignored(entry.path()))
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
    {
        let path = entry.path();
        let Ok(content) = fs::read_to_string(path) else {
            continue;
        };
        for (index, line) in content.lines().enumerate() {
            if line.to_ascii_lowercase().contains(&needle) {
                hits.push(SearchHit {
                    path: path.to_string_lossy().into_owned(),
                    line: index + 1,
                    preview: line.trim().chars().take(240).collect(),
                });
                if hits.len() >= 200 {
                    return Ok(hits);
                }
            }
        }
    }
    Ok(hits)
}

fn is_ignored(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| {
            matches!(
                name,
                ".git" | "target" | "node_modules" | ".venv" | "__pycache__" | "dist" | "build"
            )
        })
        .unwrap_or(false)
}
