// Downloaded paks and copies of mods added from disk are never deleted on their own.
// This finds the ones no profile refers to any more. A mod that is only switched off still
// counts as referred to; it has to be gone from every profile before its files are unused.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use fs_err as fs;

pub struct UnusedFiles {
    pub files: Vec<PathBuf>,
    pub bytes: u64,
}

impl UnusedFiles {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Rounded the way a file manager shows it, so the number is recognisable.
    pub fn size_text(&self) -> String {
        let mb = self.bytes as f64 / (1024.0 * 1024.0);
        if mb >= 1024.0 {
            format!("{:.1} GB", mb / 1024.0)
        } else if mb >= 1.0 {
            format!("{mb:.0} MB")
        } else {
            format!("{:.0} KB", self.bytes as f64 / 1024.0)
        }
    }
}

/// Every spec in every profile, switched on or off, plus the ones inside groups.
pub fn find_for(state: &crate::state::State) -> UnusedFiles {
    let mut specs = Vec::new();
    for profile in state.mod_data.profiles.values() {
        for entry in &profile.mods {
            match entry {
                crate::state::ModOrGroup::Individual(mc) => specs.push(mc.spec.clone()),
                crate::state::ModOrGroup::Group { group_name, .. } => {
                    if let Some(group) = state.mod_data.groups.get(group_name) {
                        specs.extend(group.mods.iter().map(|m| m.spec.clone()));
                    }
                }
            }
        }
    }

    let keep_local = specs
        .iter()
        .filter_map(|spec| {
            let path = Path::new(&spec.url);
            Some((
                path.parent()?.file_name()?.to_string_lossy().into_owned(),
                path.file_name()?.to_string_lossy().into_owned(),
            ))
        })
        .collect();
    let keep_blobs = crate::providers::modio::blobs_in_use(state.store.cache(), specs.iter());

    find(
        state.store.blob_dir(),
        &state.dirs.local_mods(),
        &keep_blobs,
        &keep_local,
    )
}

/// `keep_blobs` are blob file names, `keep_local` the (folder, file name) pairs of the
/// copies still in use. Both are compared without case, since Windows paths vary in it.
pub fn find(
    blob_dir: &Path,
    local_dir: &Path,
    keep_blobs: &HashSet<String>,
    keep_local: &HashSet<(String, String)>,
) -> UnusedFiles {
    let keep_blobs = keep_blobs.iter().map(|s| s.to_lowercase()).collect::<HashSet<_>>();
    let keep_local = keep_local
        .iter()
        .map(|(d, f)| (d.to_lowercase(), f.to_lowercase()))
        .collect::<HashSet<_>>();
    let mut files = Vec::new();

    for entry in read_dir(blob_dir) {
        if entry.is_file() && !keep_blobs.contains(&name_of(&entry)) {
            files.push(entry);
        }
    }

    // one folder per copy, named after the file's hash
    for folder in read_dir(local_dir) {
        let hash = name_of(&folder);
        for entry in read_dir(&folder) {
            if entry.is_file() && !keep_local.contains(&(hash.clone(), name_of(&entry))) {
                files.push(entry);
            }
        }
    }

    let bytes = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
    UnusedFiles { files, bytes }
}

/// Returns how many were removed. A file that will not go is left alone and reported, so
/// one locked file cannot stop the rest.
pub fn remove(unused: &UnusedFiles, local_dir: &Path) -> (usize, Vec<String>) {
    let mut removed = 0;
    let mut failed = Vec::new();
    for file in &unused.files {
        match fs::remove_file(file) {
            Ok(()) => removed += 1,
            Err(e) => failed.push(format!("{e}")),
        }
    }
    // remove_dir only takes empty ones, and only inside the copies folder
    for folder in unused.files.iter().filter_map(|f| f.parent()) {
        if folder.parent() == Some(local_dir) {
            fs::remove_dir(folder).ok();
        }
    }
    (removed, failed)
}

fn read_dir(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect())
        .unwrap_or_default()
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or(OsStr::new(""))
        .to_string_lossy()
        .to_lowercase()
}
