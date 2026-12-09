//! `/tmp`: the one place a person can write, kept in memory and gone at
//! reboot.
//!
//! The kernel holds it as one versioned blob, a ustar archive of at most
//! [`MOST`] bytes, which every program with a window can read and replace
//! (`window::TMP_GET`, `TMP_PUT`, `TMP_COMMIT`). Everything that makes it a
//! tree is here, where the host tests reach it: reading the blob into a
//! [`Tree`], changing it the way `mkdir`, `touch`, `cp`, `mv` and `rm` do,
//! and writing it back. A change is made to the version it was read at and
//! is refused if the blob changed meanwhile, so two programs writing at
//! once cannot lose each other's work: the loser reads again and retries.
//!
//! What any program may write is not trusted by what reads it: the blob is
//! parsed as any archive is (bad ones are errors), and only what lies under
//! `/tmp` is ever taken from it, so nothing put there can stand in for a
//! file elsewhere in the tree.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fs::{self, parent_of, Fs};

/// The folder.
pub const TMP: &str = "/tmp";
/// Most the archive may be, in bytes: room for a few small files.
pub const MOST: usize = 64 * 1024;
/// What every command says about a path outside it.
pub const READ_ONLY: &str = "cannot write files: the file system is read-only";

/// Whether `path` (absolute) is `/tmp` or inside it.
pub fn inside(path: &str) -> bool {
    path == TMP || path.starts_with("/tmp/")
}

/// What is in `/tmp`: each path under it (absolute), and a file's bytes or
/// `None` for a folder. Sorted by path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree {
    entries: Vec<(String, Option<Vec<u8>>)>,
}

impl Tree {
    /// Read the kernel's blob. Anything not under `/tmp`, and an archive
    /// that does not read, gives nothing: an empty `/tmp`.
    pub fn from_tar(bytes: &[u8]) -> Tree {
        let Ok(fs) = Fs::from_tar(bytes) else {
            return Tree::default();
        };
        let mut entries: Vec<(String, Option<Vec<u8>>)> = fs
            .under(TMP)
            .filter(|node| node.path != TMP)
            .map(|node| (node.path.clone(), (!node.is_dir()).then(|| node.data.to_vec())))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        Tree { entries }
    }

    /// The blob again: a ustar archive with `tmp/` and everything in it.
    pub fn to_tar(&self) -> Vec<u8> {
        let mut out = Vec::new();
        header(&mut out, "tmp/", None);
        for (path, data) in &self.entries {
            let name = &path[1..];
            match data {
                None => header(&mut out, &format!("{name}/"), None),
                Some(bytes) => {
                    header(&mut out, name, Some(bytes.len()));
                    out.extend_from_slice(bytes);
                    out.resize(out.len().div_ceil(512) * 512, 0);
                }
            }
        }
        out.resize(out.len() + 1024, 0);
        out
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn find(&self, path: &str) -> Option<usize> {
        self.entries.binary_search_by(|(at, _)| at.as_str().cmp(path)).ok()
    }

    pub fn is_dir(&self, path: &str) -> bool {
        path == TMP || self.find(path).is_some_and(|index| self.entries[index].1.is_none())
    }

    pub fn exists(&self, path: &str) -> bool {
        path == TMP || self.find(path).is_some()
    }

    fn put(&mut self, path: &str, data: Option<Vec<u8>>) {
        match self.entries.binary_search_by(|(at, _)| at.as_str().cmp(path)) {
            Ok(index) => self.entries[index].1 = data,
            Err(index) => self.entries.insert(index, (String::from(path), data)),
        }
    }

    /// A new path's checks: inside, a name the archive can hold, its
    /// folder there.
    fn room_for(&self, path: &str) -> Result<(), String> {
        if !inside(path) || path == TMP {
            return Err(format!("{path}: {READ_ONLY}"));
        }
        // ustar's name field: 100 bytes, less the `/` a folder ends with.
        if path.len() > 98 {
            return Err(format!("{path}: name too long"));
        }
        let parent = parent_of(path).unwrap_or(TMP);
        if !self.is_dir(parent) {
            return Err(format!("{parent}: no such folder"));
        }
        Ok(())
    }

    /// `mkdir`; with `parents`, as `mkdir -p`: every folder on the way, and
    /// no complaint if it is there.
    pub fn mkdir(&mut self, path: &str, parents: bool) -> Result<(), String> {
        if self.exists(path) {
            return if parents && self.is_dir(path) { Ok(()) } else { Err(format!("{path}: exists")) };
        }
        if parents {
            if let Some(parent) = parent_of(path).filter(|parent| inside(parent) && !self.exists(parent)) {
                let parent = String::from(parent);
                self.mkdir(&parent, true)?;
            }
        }
        self.room_for(path)?;
        self.put(path, None);
        Ok(())
    }

    /// `touch`: an empty file if there is nothing there.
    pub fn touch(&mut self, path: &str) -> Result<(), String> {
        if self.exists(path) {
            return Ok(());
        }
        self.room_for(path)?;
        self.put(path, Some(Vec::new()));
        Ok(())
    }

    /// A file at `path` holding `data`, made or replaced.
    pub fn write(&mut self, path: &str, data: &[u8]) -> Result<(), String> {
        if self.is_dir(path) {
            return Err(format!("{path}: is a folder"));
        }
        if !self.exists(path) {
            self.room_for(path)?;
        }
        self.put(path, Some(data.to_vec()));
        Ok(())
    }

    /// `rm`: a file, or with `recursive` a folder and all in it.
    pub fn remove(&mut self, path: &str, recursive: bool) -> Result<(), String> {
        if path == TMP {
            return Err(format!("{TMP}: stays; empty it with rm -r {TMP}/*"));
        }
        if !self.exists(path) {
            return Err(format!("{path}: no such file"));
        }
        if self.is_dir(path) && !recursive {
            return Err(format!("{path}: is a folder (rm -r)"));
        }
        let inner = format!("{path}/");
        self.entries.retain(|(at, _)| at != path && !at.starts_with(&inner));
        Ok(())
    }

    /// `mv`: `from` to `to`, or into `to` if that is a folder; a folder
    /// moves with all in it.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        if from == TMP || !self.exists(from) {
            return Err(format!("{from}: no such file"));
        }
        let to = if self.is_dir(to) { format!("{to}/{}", fs::name_of(from)) } else { String::from(to) };
        if to == from {
            return Ok(());
        }
        if to.starts_with(&format!("{from}/")) {
            return Err(format!("{to}: inside {from}"));
        }
        if self.is_dir(&to) {
            return Err(format!("{to}: is a folder"));
        }
        if self.is_dir(from) && self.exists(&to) {
            return Err(format!("{to}: exists"));
        }
        self.room_for(&to)?;
        let inner = format!("{from}/");
        let moved: Vec<(String, Option<Vec<u8>>)> = self
            .entries
            .iter()
            .filter(|(at, _)| at == from || at.starts_with(&inner))
            .map(|(at, data)| (format!("{to}{}", &at[from.len()..]), data.clone()))
            .collect();
        if moved.iter().any(|(at, _)| at.len() > 98) {
            return Err(format!("{to}: name too long"));
        }
        self.entries.retain(|(at, _)| at != from && !at.starts_with(&inner));
        for (at, data) in moved {
            self.put(&at, data);
        }
        Ok(())
    }
}

/// One ustar header: a folder if `size` is `None`.
fn header(out: &mut Vec<u8>, name: &str, size: Option<usize>) {
    let mut block = [0u8; 512];
    let name = &name.as_bytes()[..name.len().min(99)];
    block[..name.len()].copy_from_slice(name);
    let mode: &[u8] = if size.is_none() { b"0000755\0" } else { b"0000644\0" };
    block[100..108].copy_from_slice(mode);
    block[108..116].copy_from_slice(b"0000000\0");
    block[116..124].copy_from_slice(b"0000000\0");
    block[124..136].copy_from_slice(format!("{:011o}\0", size.unwrap_or(0)).as_bytes());
    block[136..148].copy_from_slice(b"00000000000\0");
    block[156] = if size.is_none() { b'5' } else { b'0' };
    block[257..263].copy_from_slice(b"ustar\0");
    block[263..265].copy_from_slice(b"00");
    block[148..156].copy_from_slice(b"        ");
    let sum: u32 = block.iter().map(|b| *b as u32).sum();
    block[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    out.extend_from_slice(&block);
}
