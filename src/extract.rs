// Hands a mod's own files back to the user. mod.io serves each mod as a zip holding a pak,
// and the app already has that zip, so neither a browser nor an account is needed here.

use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use fs_err as fs;

/// Trims what a mod name may contain down to what a file name may.
pub fn file_stem(name: &str) -> String {
    let cleaned = name
        .chars()
        .map(|c| if r#"\/:*?"<>|"#.contains(c) { ' ' } else { c })
        .collect::<String>();
    let trimmed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.is_empty() {
        "mod".to_string()
    } else {
        trimmed
    }
}

/// Writes the mod's pak into `dest_dir` and returns where it landed.
pub fn save_pak(source: &Path, dest_dir: &Path, stem: &str) -> Result<PathBuf> {
    let mut pak = open_pak(source)?;
    let mut bytes = Vec::new();
    pak.read_to_end(&mut bytes)?;

    let dest = free_path(dest_dir, stem, "pak");
    fs::write(&dest, &bytes)?;
    Ok(dest)
}

/// Unpacks every asset into a folder of its own, and returns that folder and the file count.
pub fn unpack(source: &Path, dest_dir: &Path, stem: &str) -> Result<(PathBuf, usize)> {
    let mut pak = open_pak(source)?;
    let reader = repak::PakBuilder::new()
        .reader(&mut pak)
        .context("this mod's file is not a pak")?;

    let root = free_path(dest_dir, stem, "");
    let mount = PathBuf::from(reader.mount_point());
    let mut written = 0;
    for entry in reader.files() {
        let data = reader.get(&entry, &mut pak)?;
        // the mount point is the engine's, and nobody wants those three levels on disk
        let mounted = mount.join(&entry);
        let relative = mounted.strip_prefix("../../../").unwrap_or(Path::new(&entry));
        let dest = root.join(relative);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::File::create(&dest)?.write_all(&data)?;
        written += 1;
    }
    Ok((root, written))
}

/// mod.io serves a zip with the pak inside; a file added from disk is already the pak.
fn open_pak(source: &Path) -> Result<Box<dyn crate::providers::ReadSeek>> {
    crate::get_pak_from_data(Box::new(BufReader::new(fs::File::open(source)?)))
}

/// Never overwrites: a second export of the same mod becomes "name (2)".
fn free_path(dir: &Path, stem: &str, extension: &str) -> PathBuf {
    let named = |n: usize| {
        let stem = if n == 1 {
            stem.to_string()
        } else {
            format!("{stem} ({n})")
        };
        dir.join(if extension.is_empty() {
            stem
        } else {
            format!("{stem}.{extension}")
        })
    };
    (1..).map(named).find(|p| !p.exists()).unwrap()
}
