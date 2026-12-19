use std::fmt;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use image::{DynamicImage, ImageReader};
use ratatui_image::picker::Picker;
use ratatui_image::protocol::{StatefulProtocol, StatefulProtocolType};

use crate::entry::{Entry, FileKind};
use crate::format::{full_modified, human_size};

const TEXT_LIMIT: u64 = 64 * 1024;
const MAX_PREVIEW_LINES: usize = 300;
const MAX_FOLDER_NAMES: usize = 200;

/// Everything the preview panel needs to render one selected entry.
#[derive(Debug)]
pub struct Preview {
    pub title: String,
    pub icon: &'static str,
    pub kind: FileKind,
    pub subtitle: String,
    pub facts: Vec<(&'static str, String)>,
    pub body: PreviewBody,
}

#[derive(Debug)]
pub enum PreviewBody {
    Text {
        lines: Vec<String>,
        truncated: bool,
    },
    Names {
        entries: Vec<NamePreview>,
        more: usize,
    },
    Image(Box<ImagePreview>),
    Note(String),
}

/// A decoded image plus the lazily created terminal protocol state. Keeping the
/// protocol on the preview means resizing and encoding happen only when the
/// image is actually drawn and are reused between frames.
pub struct ImagePreview {
    pub width: u32,
    pub height: u32,
    source: Option<DynamicImage>,
    protocol: Option<StatefulProtocol>,
}

impl ImagePreview {
    fn new(image: DynamicImage) -> Self {
        Self {
            width: image.width(),
            height: image.height(),
            source: Some(image),
            protocol: None,
        }
    }

    pub fn protocol(&mut self, picker: &Picker) -> &mut StatefulProtocol {
        if self.protocol.is_none() {
            let image = self
                .source
                .take()
                .expect("image source is only consumed when creating the protocol");
            self.protocol = Some(picker.new_resize_protocol(image));
        }
        self.protocol
            .as_mut()
            .expect("protocol was created above when missing")
    }
}

impl Drop for ImagePreview {
    fn drop(&mut self) {
        // Kitty keeps transmitted image data until it is explicitly deleted or
        // evicted. Drop runs between frames (or after terminal restore), so
        // the freed sequence can be written straight to stdout safely.
        let Some(protocol) = &self.protocol else {
            return;
        };
        if let StatefulProtocolType::Kitty(kitty) = protocol.protocol_type()
            && let Some(sequence) = kitty.delete_sequence()
        {
            let mut stdout = std::io::stdout().lock();
            let _ = stdout.write_all(sequence.as_bytes());
            let _ = stdout.flush();
        }
    }
}

impl fmt::Debug for ImagePreview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImagePreview")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("ready", &self.protocol.is_some())
            .finish()
    }
}

#[derive(Debug, Clone)]
pub struct NamePreview {
    pub name: String,
    pub is_dir: bool,
    pub is_symlink: bool,
}

pub fn build_preview(entry: &Entry, show_hidden: bool) -> Preview {
    let mut facts: Vec<(&'static str, String)> = Vec::new();

    if entry.is_symlink
        && let Ok(target) = fs::read_link(&entry.path)
    {
        facts.push(("Link", target.to_string_lossy().into_owned()));
    }

    if entry.is_dir {
        let folder = scan_folder(&entry.path, show_hidden);
        facts.push(("Items", folder.items_label));
        facts.push(("Modified", full_modified(entry.modified)));
        return Preview {
            title: entry.name.clone(),
            icon: FileKind::Directory.glyph(),
            kind: FileKind::Directory,
            subtitle: entry.kind_label(),
            facts,
            body: folder.body,
        };
    }

    facts.push(("Size", human_size(entry.size)));
    facts.push(("Modified", full_modified(entry.modified)));

    let broken_link = entry.is_symlink && fs::metadata(&entry.path).is_err();
    let body = if broken_link {
        PreviewBody::Note("This link points to a missing target.".to_string())
    } else if entry.is_image() {
        match read_image_preview(&entry.path) {
            Ok(image) => {
                facts.push(("Pixels", format!("{} × {}", image.width, image.height)));
                PreviewBody::Image(Box::new(image))
            }
            Err(error) => {
                PreviewBody::Note(format!("Could not decode this image preview.\n{error}"))
            }
        }
    } else if should_try_text(entry.kind) {
        match read_text_preview(&entry.path) {
            Some(text) if text.lines.is_empty() && !text.truncated => {
                PreviewBody::Note("This file is empty.".to_string())
            }
            Some(text) => PreviewBody::Text {
                lines: text.lines,
                truncated: text.truncated,
            },
            None => PreviewBody::Note(binary_note(entry.kind).to_string()),
        }
    } else {
        PreviewBody::Note(binary_note(entry.kind).to_string())
    };

    Preview {
        title: entry.name.clone(),
        icon: entry.kind.glyph(),
        kind: entry.kind,
        subtitle: entry.kind_label(),
        facts,
        body,
    }
}

fn read_image_preview(path: &Path) -> Result<ImagePreview, String> {
    let reader = ImageReader::open(path).map_err(|error| error.to_string())?;
    let image = reader
        .with_guessed_format()
        .map_err(|error| error.to_string())?
        .decode()
        .map_err(|error| error.to_string())?;
    Ok(ImagePreview::new(image))
}

fn should_try_text(kind: FileKind) -> bool {
    matches!(
        kind,
        FileKind::Code | FileKind::Text | FileKind::Other | FileKind::Symlink
    )
}

fn binary_note(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Image => {
            "Could not decode this image preview.\nOpen it with the default app to view it."
        }
        FileKind::Audio => {
            "Audio playback is not available here.\nOpen it with the default app to play it."
        }
        FileKind::Video => {
            "Video preview is not available in the terminal.\nOpen it with the default app to view it."
        }
        FileKind::Archive => {
            "Archive contents are not previewed.\nOpen it with the default app to inspect it."
        }
        FileKind::Document => {
            "Document contents are not previewed here.\nOpen it with the default app to view it."
        }
        FileKind::Executable => {
            "This is an executable file.\nOpen it with the default app or Open with… to run it."
        }
        FileKind::Code | FileKind::Text | FileKind::Other | FileKind::Symlink => {
            "This file looks like binary data.\nOpen it with the default app or Open with… to inspect it."
        }
        FileKind::Directory => "Folder preview is not available.",
    }
}

struct FolderScan {
    items_label: String,
    body: PreviewBody,
}

fn scan_folder(path: &Path, show_hidden: bool) -> FolderScan {
    let reader = match fs::read_dir(path) {
        Ok(reader) => reader,
        Err(error) => {
            return FolderScan {
                items_label: "—".to_string(),
                body: PreviewBody::Note(format!("Cannot read this folder.\n{error}")),
            };
        }
    };

    let mut visible_count = 0usize;
    let mut hidden_count = 0usize;
    let mut names: Vec<NamePreview> = Vec::new();

    for item in reader.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        let is_hidden = name.starts_with('.');
        if is_hidden {
            hidden_count += 1;
            if !show_hidden {
                continue;
            }
        }
        visible_count += 1;

        if names.len() >= MAX_FOLDER_NAMES {
            continue;
        }

        let is_symlink = item
            .file_type()
            .map(|kind| kind.is_symlink())
            .unwrap_or(false);
        let meta = if is_symlink {
            fs::metadata(item.path()).ok()
        } else {
            item.metadata().ok()
        };
        let is_dir = meta.map(|meta| meta.is_dir()).unwrap_or(false);
        names.push(NamePreview {
            name,
            is_dir,
            is_symlink,
        });
    }

    names.sort_by_cached_key(|item| {
        (
            if item.is_dir { 0u8 } else { 1u8 },
            item.name.to_lowercase(),
        )
    });

    let mut items_label = format!(
        "{} {}",
        visible_count,
        if visible_count == 1 { "item" } else { "items" }
    );
    if hidden_count > 0 && !show_hidden {
        items_label.push_str(&format!(" · {hidden_count} hidden"));
    }

    let body = if visible_count == 0 && hidden_count > 0 && !show_hidden {
        PreviewBody::Note(
            "This folder only has hidden items.\nToggle hidden files to show them.".to_string(),
        )
    } else if visible_count == 0 {
        PreviewBody::Note("This folder is empty.".to_string())
    } else {
        let more = visible_count.saturating_sub(names.len());
        PreviewBody::Names {
            entries: names,
            more,
        }
    };

    FolderScan { items_label, body }
}

struct TextPreview {
    lines: Vec<String>,
    truncated: bool,
}

fn read_text_preview(path: &Path) -> Option<TextPreview> {
    let file = File::open(path).ok()?;
    let mut buffer = Vec::new();
    file.take(TEXT_LIMIT + 1).read_to_end(&mut buffer).ok()?;

    let truncated_bytes = buffer.len() as u64 > TEXT_LIMIT;
    if truncated_bytes {
        buffer.truncate(TEXT_LIMIT as usize);
    }

    if buffer.contains(&0) {
        return None;
    }

    // Mostly-control bytes usually mean binary data rather than text.
    let sample = &buffer[..buffer.len().min(8192)];
    if !sample.is_empty() {
        let controls = sample
            .iter()
            .filter(|&&byte| byte < 0x20 && !matches!(byte, b'\n' | b'\r' | b'\t' | 0x0c))
            .count();
        if controls * 10 > sample.len() {
            return None;
        }
    }

    let valid = match std::str::from_utf8(&buffer) {
        Ok(text) => text,
        // A truncated preview can cut a multi-byte character; keep the valid part.
        Err(error) if truncated_bytes && error.error_len().is_none() => {
            std::str::from_utf8(&buffer[..error.valid_up_to()]).ok()?
        }
        Err(_) => return None,
    };

    let text = valid.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = Vec::new();
    let mut truncated = truncated_bytes;

    for line in text.lines() {
        if lines.len() >= MAX_PREVIEW_LINES {
            truncated = true;
            break;
        }
        let mut clean = line.replace('\t', "    ");
        clean.retain(|ch| !ch.is_control());
        lines.push(clean);
    }

    Some(TextPreview { lines, truncated })
}
