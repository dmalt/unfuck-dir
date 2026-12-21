use chrono::{DateTime, Local};
use std::collections::HashMap;
use std::{fs, io, path, sync};

const TYPE_TO_EXTS: &[(&str, &[&str])] = &[
    (
        "Images",
        &[
            "jpg", "jpeg", "png", "gif", "bmp", "tif", "tiff", "webp", "avif", "heic", "heif",
            "svg", "ico", "psd", "ai", "eps", "dng", "cr2", "nef", "arw", "raw", "xmp", "aae",
        ],
    ),
    (
        "Books",
        &["epub", "mobi", "azw3", "fb2", "djvu", "cbz", "cbr"],
    ),
    (
        "Documents",
        &[
            "txt", "rtf", "md", "pdf", "doc", "docx", "odt", "pages", "tex", "html", "htm", "xls",
            "xlsx", "ods", "numbers", "ppt", "pptx", "odp", "key",
        ],
    ),
    (
        "Data",
        &[
            "csv", "tsv", "json", "jsonl", "ndjson", "xml", "yaml", "yml", "toml", "ini",
            "parquet", "avro", "orc", "db", "sqlite", "sqlite3",
        ],
    ),
    (
        "Archives",
        &[
            "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst", "iso",
        ],
    ),
    (
        "Code",
        &[
            "py", "ipynb", "sh", "bash", "zsh", "fish", "go", "rs", "lua", "c", "h", "cpp", "hpp",
            "cc", "java", "kt", "swift", "rb", "php", "pl", "r", "sql", "js", "mjs", "cjs", "ts",
            "tsx", "jsx", "css", "scss", "hs", "ex", "exs", "zig", "vim", "el", "patch", "diff",
            "ncu-rep",
        ],
    ),
    (
        "Apps",
        &[
            "dmg", "pkg", "app", "exe", "msi", "deb", "rpm", "appimage", "apk", "snap",
        ],
    ),
    ("Fonts", &["ttf", "otf", "ttc", "woff", "woff2"]),
    ("Keyboard Layouts", &["uf2", "keymap"]),
    ("GPS_Tracks", &["gpx", "tcx", "fit", "kml", "kmz"]),
    (
        "Videos",
        &[
            "mp4", "m4v", "mkv", "avi", "mov", "webm", "wmv", "flv", "mpg", "mpeg", "3gp", "srt",
            "vtt", "ass",
        ],
    ),
    ("Torrents", &["torrent"]),
    (
        "Music",
        &[
            "mp3", "m4a", "aac", "flac", "alac", "wav", "aiff", "aif", "ogg", "opus", "wma", "mid",
            "midi", "cue", "m3u", "dff",
        ],
    ),
];

static EXT_TO_TYPE: sync::LazyLock<HashMap<&str, &str>> = sync::LazyLock::new(|| {
    let mut ext_to_type = HashMap::new();
    for (file_type, extensions) in TYPE_TO_EXTS {
        for ext in *extensions {
            ext_to_type.insert(*ext, *file_type);
        }
    }
    ext_to_type
});

const UNKNOWN_FILE_TYPE: &str = "Other";
const DIR_TYPE_THRESH: f32 = 0.7;

fn get_file_type(path: &path::Path) -> Option<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)?;
    Some(EXT_TO_TYPE.get(ext.as_str())?.to_string())
}

pub fn format_type_to_exts() -> String {
    let mut res = String::new();

    let mut sorted: Vec<_> = TYPE_TO_EXTS.iter().collect();
    sorted.sort_by_key(|(file_type, _)| file_type);

    for (file_type, extensions) in sorted {
        res.push_str(format!("\n{:<20} :: ", file_type).as_str());

        let mut ext_sorted = extensions.to_vec();
        ext_sorted.sort();

        res.push_str(ext_sorted.join(", ").as_str());
    }
    res.push_str(format!("\n{:<20} :: ", UNKNOWN_FILE_TYPE).as_str());
    res.push_str("<everything else>");
    res
}

fn count_ftypes_into(dir: &path::Path, counts: &mut HashMap<String, usize>) -> io::Result<()> {
    let files = fs::read_dir(dir)?;
    for file in files {
        let Ok(entry) = file else {
            *counts.entry(UNKNOWN_FILE_TYPE.to_string()).or_default() += 1;
            continue;
        };
        let path = entry.path();
        if path.is_dir() {
            count_ftypes_into(&path, counts)?;
        } else if path.is_file() {
            let ftype = get_file_type(&path).unwrap_or(UNKNOWN_FILE_TYPE.to_string());
            *counts.entry(ftype).or_default() += 1;
        } else {
            *counts.entry(UNKNOWN_FILE_TYPE.to_string()).or_default() += 1;
        }
    }
    Ok(())
}

fn get_dir_type(dir: &path::Path) -> Option<String> {
    const {
        assert!(
            DIR_TYPE_THRESH > 0.5,
            "ties would be decided by HashMap order"
        )
    };
    let mut counts: HashMap<String, usize> = HashMap::new();
    count_ftypes_into(dir, &mut counts).ok()?;

    let total: usize = counts.values().sum();
    let (top_type, top_count) = counts.into_iter().max_by_key(|(_, c)| *c)?;
    if top_type == UNKNOWN_FILE_TYPE || (top_count as f32) < (total as f32) * DIR_TYPE_THRESH {
        return None;
    }
    Some(top_type)
}

fn is_our_dir(path: &path::Path) -> bool {
    let fname = path.file_name().expect("read_dir entries have a file name");
    fname == UNKNOWN_FILE_TYPE || TYPE_TO_EXTS.iter().any(|(t, _)| *t == fname)
}

/// Group files by the filetype
pub fn by_type(files: impl Iterator<Item = fs::DirEntry>) -> HashMap<String, Vec<path::PathBuf>> {
    let mut files_by_type: HashMap<String, Vec<path::PathBuf>> = HashMap::new();

    for file in files {
        let path = file.path();

        let file_type = if path.is_dir() && !is_our_dir(&path) {
            get_dir_type(&path).unwrap_or(UNKNOWN_FILE_TYPE.to_string())
        } else if path.is_file() {
            get_file_type(&path).unwrap_or(UNKNOWN_FILE_TYPE.to_string())
        } else {
            // we don't touch the unknown stuff as the minimally-invasive option.
            continue;
        };
        files_by_type.entry(file_type).or_default().push(path);
    }
    files_by_type
}

/// Group files by modification date
pub fn by_date(
    files: impl Iterator<Item = fs::DirEntry>,
) -> io::Result<HashMap<String, Vec<path::PathBuf>>> {
    let mut files_by_date: HashMap<String, Vec<path::PathBuf>> = HashMap::new();

    for file in files {
        let path = file.path();
        if !path.is_file() {
            continue;
        }
        let meta = path.metadata()?;

        let datetime: DateTime<Local> = meta.modified()?.into();
        let date_string: String = datetime.format("%d-%m-%Y").to_string();
        files_by_date.entry(date_string).or_default().push(path);
    }
    Ok(files_by_date)
}

#[cfg(test)]
mod tests {
    use crate::group::TYPE_TO_EXTS;
    use std::collections::HashMap;

    #[test]
    fn no_ext_appears_in_two_categories() {
        let mut seen: HashMap<&str, &str> = HashMap::new();
        for (ftype, exts) in TYPE_TO_EXTS {
            for ext in *exts {
                if let Some(prev) = seen.insert(ext, ftype) {
                    panic!("'{ext}' appears in both {prev} and {ftype}");
                }
            }
        }
    }

    mod by_type {
        use crate::group::by_type;
        use std::fs;
        use tempfile::tempdir;

        #[test]
        fn our_folders_not_grouped() {
            let dir = tempdir().unwrap();
            let root = dir.path();
            fs::create_dir(root.join("Documents")).unwrap();
            fs::write(root.join("Documents/a.pdf"), "").unwrap();

            let entries = fs::read_dir(root).unwrap().map(Result::unwrap);
            let groups = by_type(entries);

            assert!(groups.is_empty());
        }

        #[test]
        fn other_folders_do_get_grouped() {
            let dir = tempdir().unwrap();
            let root = dir.path();
            fs::create_dir(root.join("report")).unwrap();
            fs::write(root.join("report/a.pdf"), "").unwrap();

            let entries = fs::read_dir(root).unwrap().map(Result::unwrap);
            let groups = by_type(entries);

            let docs = groups
                .get("Documents")
                .expect("report should get grouped as Documents");
            assert_eq!(docs, &vec![root.join("report")]);
        }

        #[test]
        fn partial_downloads_shouldnt_move() {

        }
    }
}
