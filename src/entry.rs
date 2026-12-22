use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FileKind {
    Directory,
    Symlink,
    Image,
    Audio,
    Video,
    Archive,
    Code,
    Document,
    Text,
    Executable,
    Other,
}

impl FileKind {
    /// Two-column icon cell used in tables and directory previews.
    /// Multi-character glyphs are not padded so they fit in two columns.
    pub fn icon(self) -> &'static str {
        match self {
            Self::Directory => "\u{f07b} ",
            Self::Symlink => "\u{f0c1} ",
            Self::Image => "\u{f03e} ",
            Self::Audio => "\u{f001} ",
            Self::Video => "\u{f03d} ",
            Self::Archive => "\u{f187} ",
            Self::Code => "\u{f121} ",
            Self::Document => "\u{f15c} ",
            Self::Text => "\u{f0f6} ",
            Self::Executable => "\u{f120} ",
            Self::Other => "\u{f15b} ",
        }
    }

    /// Glyph without the trailing cell padding.
    pub fn glyph(self) -> &'static str {
        self.icon().trim_end()
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub kind: FileKind,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub created: Option<SystemTime>,
    pub accessed: Option<SystemTime>,
    extension: String,
}

impl Entry {
    pub fn load(path: PathBuf, name: String) -> Option<Self> {
        let link_meta = fs::symlink_metadata(&path).ok()?;
        let is_symlink = link_meta.file_type().is_symlink();
        let meta = if is_symlink {
            fs::metadata(&path).unwrap_or(link_meta)
        } else {
            link_meta
        };

        let is_dir = meta.is_dir();
        let size = if is_dir { 0 } else { meta.len() };
        let modified = meta.modified().ok();
        let created = meta.created().ok();
        let accessed = meta.accessed().ok();
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();

        let kind = if is_dir {
            FileKind::Directory
        } else if is_symlink {
            FileKind::Symlink
        } else {
            let kind = classify(&extension);
            if kind == FileKind::Other && is_executable(&meta) {
                FileKind::Executable
            } else {
                kind
            }
        };

        Some(Self {
            name,
            path,
            is_dir,
            is_symlink,
            kind,
            size,
            modified,
            created,
            accessed,
            extension,
        })
    }

    /// Images, and symlinks whose own name has an image extension. The preview
    /// decodes the target through the link when it exists.
    pub fn is_image(&self) -> bool {
        self.kind == FileKind::Image
            || (self.kind == FileKind::Symlink && classify(&self.extension) == FileKind::Image)
    }

    /// Human description of the file type, shown in the preview panel.
    pub fn kind_label(&self) -> String {
        if self.is_dir {
            return if self.is_symlink {
                "Folder · symlink".to_string()
            } else {
                "Folder".to_string()
            };
        }

        let ext = self.extension.as_str();
        let upper = || ext.to_ascii_uppercase();
        match self.kind {
            FileKind::Directory => "Folder".to_string(),
            FileKind::Symlink => {
                if ext.is_empty() {
                    "Symbolic link".to_string()
                } else {
                    format!("Symbolic link · {}", upper())
                }
            }
            FileKind::Code => match ext {
                "rs" => "Rust source".to_string(),
                "py" => "Python source".to_string(),
                "js" | "mjs" | "cjs" => "JavaScript".to_string(),
                "ts" | "mts" => "TypeScript".to_string(),
                "tsx" | "jsx" => "React source".to_string(),
                "go" => "Go source".to_string(),
                "c" | "h" => "C source".to_string(),
                "cc" | "cpp" | "cxx" | "hpp" | "hh" => "C++ source".to_string(),
                "java" | "kt" | "kts" => "JVM source".to_string(),
                "rb" => "Ruby source".to_string(),
                "php" => "PHP source".to_string(),
                "swift" => "Swift source".to_string(),
                "cs" => "C# source".to_string(),
                "lua" => "Lua source".to_string(),
                "sh" | "bash" | "zsh" | "fish" => "Shell script".to_string(),
                "html" | "htm" => "HTML document".to_string(),
                "css" | "scss" | "sass" | "less" => "Stylesheet".to_string(),
                "sql" => "SQL script".to_string(),
                "toml" => "TOML config".to_string(),
                "yaml" | "yml" => "YAML config".to_string(),
                "json" | "jsonc" => "JSON data".to_string(),
                "xml" | "svg" => "XML document".to_string(),
                "md" | "markdown" => "Markdown".to_string(),
                "dockerfile" | "makefile" => "Build file".to_string(),
                _ => "Source code".to_string(),
            },
            FileKind::Text => match ext {
                "txt" => "Text file".to_string(),
                "log" => "Log file".to_string(),
                "csv" | "tsv" => "Delimited data".to_string(),
                "ini" | "cfg" | "conf" | "env" => "Config file".to_string(),
                "rst" => "reStructuredText".to_string(),
                _ => "Plain text".to_string(),
            },
            FileKind::Document => match ext {
                "pdf" => "PDF document".to_string(),
                "doc" | "docx" | "odt" | "rtf" => "Word processing".to_string(),
                "xls" | "xlsx" | "ods" => "Spreadsheet".to_string(),
                "ppt" | "pptx" | "odp" => "Presentation".to_string(),
                "epub" | "mobi" => "E-book".to_string(),
                _ => "Document".to_string(),
            },
            FileKind::Image => format!("{} image", upper()),
            FileKind::Audio => format!("{} audio", upper()),
            FileKind::Video => format!("{} video", upper()),
            FileKind::Archive => match ext {
                "zip" => "ZIP archive".to_string(),
                "tar" => "TAR archive".to_string(),
                "gz" | "tgz" => "Gzip archive".to_string(),
                "xz" | "txz" => "XZ archive".to_string(),
                "bz2" | "tbz2" => "Bzip2 archive".to_string(),
                "7z" => "7-Zip archive".to_string(),
                "rar" => "RAR archive".to_string(),
                "zst" => "Zstandard archive".to_string(),
                _ => "Archive".to_string(),
            },
            FileKind::Executable => "Executable".to_string(),
            FileKind::Other => {
                if ext.is_empty() {
                    "File".to_string()
                } else {
                    format!("{} file", upper())
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortField {
    Name,
    Size,
    Modified,
    Created,
    Accessed,
    Type,
}

impl SortField {
    pub const ALL: &'static [SortField] = &[
        SortField::Name,
        SortField::Size,
        SortField::Modified,
        SortField::Created,
        SortField::Accessed,
        SortField::Type,
    ];

    /// Stable identifier used in `settings.conf`.
    pub fn id(self) -> &'static str {
        match self {
            SortField::Name => "name",
            SortField::Size => "size",
            SortField::Modified => "modified",
            SortField::Created => "created",
            SortField::Accessed => "accessed",
            SortField::Type => "type",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "name" => Some(SortField::Name),
            "size" => Some(SortField::Size),
            "modified" | "date" | "date-modified" => Some(SortField::Modified),
            "created" | "date-created" | "birth" => Some(SortField::Created),
            "accessed" | "date-accessed" => Some(SortField::Accessed),
            "type" | "extension" | "kind" => Some(SortField::Type),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SortField::Name => "Name",
            SortField::Size => "Size",
            SortField::Modified => "Modified",
            SortField::Created => "Created",
            SortField::Accessed => "Accessed",
            SortField::Type => "Type",
        }
    }

    /// Next field in the order used by the cycle-sort command.
    pub fn next(self) -> Self {
        match self {
            SortField::Name => SortField::Size,
            SortField::Size => SortField::Modified,
            SortField::Modified => SortField::Created,
            SortField::Created => SortField::Accessed,
            SortField::Accessed => SortField::Type,
            SortField::Type => SortField::Name,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort {
    pub field: SortField,
    pub descending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Self {
            field: SortField::Name,
            descending: false,
        }
    }
}

/// Sort entries with folders always first. Within a group, `sort.field` is
/// compared in the requested direction and ties fall back to name order.
pub fn sort_entries(entries: &mut [Entry], sort: Sort) {
    entries.sort_by(|a, b| {
        let folder_order = match (a.is_dir, b.is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => std::cmp::Ordering::Equal,
        };
        if folder_order != std::cmp::Ordering::Equal {
            return folder_order;
        }

        let primary = match sort.field {
            SortField::Name => compare_names(a, b),
            SortField::Size => a.size.cmp(&b.size),
            SortField::Modified => a.modified.cmp(&b.modified),
            SortField::Created => a.created.cmp(&b.created),
            SortField::Accessed => a.accessed.cmp(&b.accessed),
            SortField::Type => a
                .extension
                .cmp(&b.extension)
                .then_with(|| a.kind.cmp(&b.kind)),
        };
        let primary = if sort.descending {
            primary.reverse()
        } else {
            primary
        };

        primary.then_with(|| compare_names(a, b))
    });
}

fn compare_names(a: &Entry, b: &Entry) -> std::cmp::Ordering {
    a.name
        .to_lowercase()
        .cmp(&b.name.to_lowercase())
        .then_with(|| a.name.cmp(&b.name))
}

/// One recursive search hit: the entry plus its path relative to the search root.
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub entry: Entry,
    pub relative: String,
}

/// Recursively search `root` for entry names containing `query`
/// (case-insensitive). Hidden entries are skipped unless `show_hidden`, and
/// symlinked folders are not followed. Returns hits and whether the result or
/// scan limit was reached.
pub fn search_entries(
    root: &Path,
    query: &str,
    show_hidden: bool,
    limit: usize,
) -> (Vec<SearchResult>, bool) {
    let needle = query.trim().to_lowercase();
    let mut results = Vec::new();
    if needle.is_empty() || limit == 0 {
        return (results, false);
    }

    const MAX_VISITED: usize = 30_000;
    let mut visited = 0usize;
    let mut truncated = false;
    let mut stack: Vec<(PathBuf, String)> = vec![(root.to_path_buf(), String::new())];

    while let Some((dir, prefix)) = stack.pop() {
        if truncated {
            break;
        }
        let Ok(read) = fs::read_dir(&dir) else {
            continue;
        };
        let mut items: Vec<_> = read.filter_map(Result::ok).collect();
        items.sort_by(|a, b| {
            let a_name = a.file_name().to_string_lossy().to_lowercase();
            let b_name = b.file_name().to_string_lossy().to_lowercase();
            a_name
                .cmp(&b_name)
                .then_with(|| a.file_name().cmp(&b.file_name()))
        });

        let mut subdirs: Vec<(PathBuf, String)> = Vec::new();
        for item in items {
            visited += 1;
            if visited > MAX_VISITED {
                truncated = true;
                break;
            }
            let name = item.file_name().to_string_lossy().into_owned();
            if !show_hidden && name.starts_with('.') {
                continue;
            }
            let path = item.path();
            let Some(entry) = Entry::load(path.clone(), name.clone()) else {
                continue;
            };
            let relative = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let is_searchable_dir = entry.is_dir && !entry.is_symlink;
            if entry.name.to_lowercase().contains(&needle) {
                results.push(SearchResult {
                    entry,
                    relative: relative.clone(),
                });
                if results.len() >= limit {
                    truncated = true;
                    break;
                }
            }
            if is_searchable_dir {
                subdirs.push((path, relative));
            }
        }
        for subdir in subdirs.into_iter().rev() {
            stack.push(subdir);
        }
    }

    (results, truncated)
}

/// Read a directory, optionally including hidden entries, sorted with
/// directories first and then case-insensitively by name.
pub fn read_entries(dir: &Path, show_hidden: bool) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for item in fs::read_dir(dir)? {
        let Ok(item) = item else { continue };
        let name = item.file_name().to_string_lossy().into_owned();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        if let Some(entry) = Entry::load(item.path(), name) {
            entries.push(entry);
        }
    }
    sort_entries(&mut entries, Sort::default());
    Ok(entries)
}

fn classify(ext: &str) -> FileKind {
    match ext {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tif" | "tiff" | "avif"
        | "heic" | "heif" | "ppm" | "pgm" => FileKind::Image,
        "mp3" | "wav" | "flac" | "ogg" | "oga" | "opus" | "m4a" | "aac" | "wma" => FileKind::Audio,
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "m4v" | "mpg" | "mpeg" | "flv" | "wmv" => {
            FileKind::Video
        }
        "zip" | "tar" | "gz" | "tgz" | "bz2" | "tbz2" | "xz" | "txz" | "7z" | "rar" | "zst"
        | "zstd" | "lz4" | "lzma" | "cab" | "iso" | "deb" | "rpm" | "jar" => FileKind::Archive,
        "rs" | "py" | "js" | "mjs" | "cjs" | "ts" | "mts" | "cts" | "jsx" | "tsx" | "go" | "c"
        | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" | "java" | "kt" | "kts" | "rb" | "php"
        | "swift" | "cs" | "lua" | "sh" | "bash" | "zsh" | "fish" | "pl" | "r" | "scala" | "ex"
        | "exs" | "erl" | "hs" | "ml" | "clj" | "vue" | "svelte" | "dart" | "zig" | "nim"
        | "html" | "htm" | "css" | "scss" | "sass" | "less" | "sql" | "toml" | "yaml" | "yml"
        | "json" | "jsonc" | "xml" | "md" | "markdown" | "dockerfile" | "makefile" | "mk"
        | "cmake" | "gradle" | "tf" | "nix" => FileKind::Code,
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "ods" | "ppt" | "pptx"
        | "odp" | "epub" | "mobi" => FileKind::Document,
        "txt" | "log" | "csv" | "tsv" | "ini" | "cfg" | "conf" | "env" | "rst" | "text" => {
            FileKind::Text
        }
        _ => FileKind::Other,
    }
}

#[cfg(unix)]
fn is_executable(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_meta: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_extensions() {
        assert_eq!(classify("rs"), FileKind::Code);
        assert_eq!(classify("png"), FileKind::Image);
        assert_eq!(classify("flac"), FileKind::Audio);
        assert_eq!(classify("mkv"), FileKind::Video);
        assert_eq!(classify("zst"), FileKind::Archive);
        assert_eq!(classify("pdf"), FileKind::Document);
        assert_eq!(classify("txt"), FileKind::Text);
        assert_eq!(classify("bin"), FileKind::Other);
    }

    #[test]
    fn recursive_search_matches_names_in_subfolders() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("fex-search-{}-{stamp}", std::process::id()));
        fs::create_dir_all(root.join("docs/nested")).unwrap();
        fs::write(root.join("report.txt"), "a").unwrap();
        fs::write(root.join("docs/report-final.md"), "b").unwrap();
        fs::write(root.join("docs/nested/REPORT.pdf"), "c").unwrap();
        fs::write(root.join(".hidden-report"), "d").unwrap();

        let (results, truncated) = search_entries(&root, "report", false, 100);
        assert!(!truncated);
        let mut relatives: Vec<String> = results.into_iter().map(|hit| hit.relative).collect();
        relatives.sort();
        assert_eq!(
            relatives,
            [
                "docs/nested/REPORT.pdf",
                "docs/report-final.md",
                "report.txt"
            ]
        );

        let (hidden, _) = search_entries(&root, "hidden", true, 100);
        assert_eq!(hidden.len(), 1);
        let (limited, truncated) = search_entries(&root, "report", false, 1);
        assert_eq!(limited.len(), 1);
        assert!(truncated);

        let _ = fs::remove_dir_all(&root);
    }
}
