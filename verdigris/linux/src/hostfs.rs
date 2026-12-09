//! A Windows program's files on Linux: the same pruned view as Verdigris on
//! CorrodeOS (`verdigris/DESIGN.md`, section 4), over the real directory tree.
//!
//! A program is allowed some paths, each a directory or a file, read-only or
//! read-write. It is shown:
//!
//! - an allowed directory whole, an allowed file only itself;
//! - a directory on the way to something allowed, with only the entries that
//!   lead to it;
//! - nothing else. Anything else is not there: it fails exactly as a name
//!   that does not exist, never as "access denied".
//!
//! `C:\` is the deepest directory holding everything allowed. Paths are
//! Windows paths (`\` or `/`, `C:` and `\\?\` optional, `.` and `..`, case
//! never matters), so `C:\Data\FILE.TXT` finds `/home/me/data/file.txt`. The
//! path rules (`corrode_view::View`) and the wildcard matcher are CorrodeOS's
//! own; what is new here is that the tree is the live file system, and that
//! a directory the person allowed read-write can be written.
//!
//! This is tidiness and Windows path semantics, not a sandbox. The program is
//! native code in this process, and Linux does not stop it making its own
//! system calls.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use corrode_view::{wildcard, View, CREATE_ALWAYS, CREATE_NEW, OPEN_ALWAYS, TRUNCATE_EXISTING};

pub const ERROR_FILE_NOT_FOUND: u32 = 2;
pub const ERROR_PATH_NOT_FOUND: u32 = 3;
pub const ERROR_ACCESS_DENIED: u32 = 5;
pub const ERROR_WRITE_PROTECT: u32 = 19;
pub const ERROR_FILE_EXISTS: u32 = 80;
pub const ERROR_INVALID_PARAMETER: u32 = 87;
pub const ERROR_ALREADY_EXISTS: u32 = 183;
pub const ERROR_DIR_NOT_EMPTY: u32 = 145;
pub const ERROR_DIRECTORY: u32 = 267;

/// A Windows error number, as `GetLastError` gives it.
pub type Fail = u32;

#[derive(Clone, Debug)]
struct Allowed {
    path: String,
    write: bool,
}

/// How a real path shows in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    Whole,
    OnTheWay,
    Hidden,
}

/// One entry of a search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub dir: bool,
    pub size: u64,
    pub read_only: bool,
}

/// A name the view found.
#[derive(Clone, Debug)]
pub struct Node {
    /// The real path.
    pub real: String,
    pub dir: bool,
    pub size: u64,
    pub read_only: bool,
}

/// What an open is to do with the real file.
#[derive(Clone, Debug)]
pub struct Opened {
    pub real: PathBuf,
    /// Whether the file is there already (for `ERROR_ALREADY_EXISTS`).
    pub existed: bool,
}

pub struct HostView {
    allowed: Vec<Allowed>,
    view: View,
    dir_cache: Mutex<HashMap<String, HashMap<String, String>>>,
}

fn within(path: &str, dir: &str) -> bool {
    path == dir || dir == "/" || path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'))
}

fn join(dir: &str, name: &str) -> String {
    if dir == "/" {
        format!("/{name}")
    } else {
        format!("{dir}/{name}")
    }
}

fn node_of(real: String) -> Option<Node> {
    let meta = fs::metadata(&real).or_else(|_| fs::symlink_metadata(&real)).ok()?;
    Some(Node {
        dir: meta.is_dir(),
        size: if meta.is_dir() { 0 } else { meta.len() },
        read_only: meta.permissions().readonly(),
        real,
    })
}

fn view_code(error: corrode_view::Error) -> Fail {
    error.code()
}

impl HostView {
    /// The view of a program whose folder is `home`, allowed `extra` as
    /// well. Every path is made absolute and symlink-free first.
    pub fn new(home: &Path, home_write: bool, extra: &[(PathBuf, bool)]) -> HostView {
        let mut allowed = Vec::new();
        for (path, write) in std::iter::once((home, home_write)).chain(extra.iter().map(|(p, w)| (p.as_path(), *w))) {
            let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            if let Some(text) = real.to_str() {
                allowed.push(Allowed { path: text.to_string(), write });
            }
        }
        let paths: Vec<&str> = allowed[1..].iter().map(|allowed| allowed.path.as_str()).collect();
        let view = View::new(&allowed[0].path, &paths);
        HostView {
            allowed,
            view,
            dir_cache: Mutex::new(HashMap::new()),
        }
    }

    fn invalidate_dir(&self, dir: &str) {
        self.dir_cache.lock().unwrap().remove(dir);
    }

    fn invalidate_parent(&self, path: &str) {
        let parent = match path.rfind('/') {
            Some(0) => "/",
            Some(pos) => &path[..pos],
            None => return,
        };
        self.invalidate_dir(parent);
    }

    pub fn home(&self) -> &str {
        self.view.home()
    }

    fn seen(&self, path: &str) -> Seen {
        if !within(path, self.view.root()) {
            return Seen::Hidden;
        }
        if self.allowed.iter().any(|allowed| within(path, &allowed.path)) {
            Seen::Whole
        } else if self.allowed.iter().any(|allowed| within(&allowed.path, path)) {
            Seen::OnTheWay
        } else {
            Seen::Hidden
        }
    }

    /// Whether the person allowed `path` to be changed.
    fn writable(&self, path: &str) -> bool {
        self.allowed.iter().any(|allowed| allowed.write && within(path, &allowed.path))
    }

    /// `C:\...` for a real path in the view.
    pub fn windows_path(&self, real: &str) -> String {
        self.view.windows_path(real)
    }

    /// `GetFullPathNameW`: made absolute and clean, asking nothing of the tree.
    pub fn full_path(&self, cwd: &str, path: &str) -> Result<String, Fail> {
        self.view.full_path(cwd, path).map_err(view_code)
    }

    /// The names from the view's root a Windows path leads through.
    fn names(&self, cwd: &str, path: &str) -> Result<Vec<String>, Fail> {
        let full = self.full_path(cwd, path)?;
        Ok(full.split('\\').skip(1).filter(|name| !name.is_empty()).map(String::from).collect())
    }

    /// The real child of `dir` called `name`: an exact match first, then the
    /// first whose name differs only in case, in sorted order.
    fn child(&self, dir: &str, name: &str) -> Option<String> {
        if name.contains('\0') {
            return None;
        }
        let direct = join(dir, name);
        if self.seen(&direct) != Seen::Hidden && fs::symlink_metadata(&direct).is_ok() {
            return Some(direct);
        }
        let lower = name.to_ascii_lowercase();
        let mut cache = self.dir_cache.lock().unwrap();
        let map = cache.entry(dir.to_string()).or_insert_with(|| {
            let mut m: HashMap<String, String> = HashMap::new();
            if let Ok(rd) = fs::read_dir(dir) {
                for entry in rd.flatten() {
                    let Ok(entry_name) = entry.file_name().into_string() else {
                        continue;
                    };
                    let candidate = join(dir, &entry_name);
                    if self.seen(&candidate) == Seen::Hidden {
                        continue;
                    }
                    let key = entry_name.to_ascii_lowercase();
                    match m.get_mut(&key) {
                        Some(best) if entry_name < *best => *best = entry_name,
                        None => {
                            m.insert(key, entry_name);
                        }
                        _ => {}
                    }
                }
            }
            m
        });
        map.get(&lower).map(|entry| join(dir, entry))
    }

    /// Where a Windows path leads: the node, or why it leads nowhere.
    pub fn find(&self, cwd: &str, path: &str) -> Result<Node, Fail> {
        let names = self.names(cwd, path)?;
        self.walk(&names)
    }

    fn walk(&self, names: &[String]) -> Result<Node, Fail> {
        if names.is_empty() {
            return node_of(self.view.root().to_string()).ok_or(ERROR_PATH_NOT_FOUND);
        }
        // Fast path: if exact casing exists inside an allowed directory, avoid component-by-component stats.
        let mut direct = String::from(self.view.root());
        let mut has_nul = false;
        for name in names {
            if name.contains('\0') {
                has_nul = true;
                break;
            }
            if direct != "/" {
                direct.push('/');
            }
            direct.push_str(name);
        }
        if !has_nul && self.seen(&direct) == Seen::Whole {
            if let Some(node) = node_of(direct) {
                return Ok(node);
            }
        }
        let mut at = self.view.root().to_string();
        let meta = fs::metadata(&at).or_else(|_| fs::symlink_metadata(&at)).map_err(|_| ERROR_PATH_NOT_FOUND)?;
        if !meta.is_dir() {
            return Err(ERROR_PATH_NOT_FOUND);
        }
        for (index, name) in names.iter().enumerate() {
            let last = index + 1 == names.len();
            let Some(child) = self.child(&at, name) else {
                return Err(if last { ERROR_FILE_NOT_FOUND } else { ERROR_PATH_NOT_FOUND });
            };
            if last {
                return node_of(child).ok_or(ERROR_FILE_NOT_FOUND);
            }
            let meta = fs::metadata(&child).or_else(|_| fs::symlink_metadata(&child)).map_err(|_| ERROR_PATH_NOT_FOUND)?;
            if !meta.is_dir() {
                return Err(ERROR_PATH_NOT_FOUND);
            }
            at = child;
        }
        unreachable!()
    }

    /// `CreateFileW`'s part the view decides: which real file, or why not.
    /// `write` is whether any right to change it was asked for.
    pub fn open(&self, cwd: &str, path: &str, write: bool, disposition: u32) -> Result<Opened, Fail> {
        if !(CREATE_NEW..=TRUNCATE_EXISTING).contains(&disposition) {
            return Err(ERROR_INVALID_PARAMETER);
        }
        let names = self.names(cwd, path)?;
        let found = self.walk(&names);
        let creates = matches!(disposition, CREATE_NEW | CREATE_ALWAYS)
            || (disposition == OPEN_ALWAYS && matches!(found, Err(ERROR_FILE_NOT_FOUND)));
        let changes = write || creates || disposition == TRUNCATE_EXISTING;
        match found {
            Ok(node) => {
                if node.dir {
                    return Err(ERROR_ACCESS_DENIED);
                }
                if disposition == CREATE_NEW {
                    return Err(ERROR_FILE_EXISTS);
                }
                if changes && !self.writable(&node.real) {
                    return Err(ERROR_WRITE_PROTECT);
                }
                Ok(Opened { real: PathBuf::from(node.real), existed: true })
            }
            Err(ERROR_FILE_NOT_FOUND) => {
                let wants_new = matches!(disposition, CREATE_NEW | CREATE_ALWAYS | OPEN_ALWAYS);
                if !wants_new {
                    // OPEN_EXISTING and TRUNCATE_EXISTING need it to be there.
                    return Err(ERROR_FILE_NOT_FOUND);
                }
                // The name is not there, in a directory the view shows: it
                // can be made only where the person allowed writing.
                let (name, dirs) = names.split_last().ok_or(ERROR_ACCESS_DENIED)?;
                let dir = self.walk(dirs)?;
                if !self.writable(&dir.real) {
                    return Err(ERROR_WRITE_PROTECT);
                }
                if name.contains('\0') {
                    return Err(ERROR_INVALID_PARAMETER);
                }
                self.invalidate_dir(&dir.real);
                Ok(Opened { real: PathBuf::from(join(&dir.real, name)), existed: false })
            }
            Err(code) => Err(code),
        }
    }

    /// `FindFirstFileW`: the entries a pattern finds, in order. The last
    /// name of `path` is the pattern; the rest names the directory.
    pub fn search(&self, cwd: &str, path: &str) -> Result<Vec<Found>, Fail> {
        let normalized: std::borrow::Cow<'_, str> = if path.contains('/') {
            std::borrow::Cow::Owned(path.replace('/', "\\"))
        } else {
            std::borrow::Cow::Borrowed(path)
        };
        let (dir, pattern) = match normalized.rfind('\\') {
            Some(at) => (&normalized[..=at], &normalized[at + 1..]),
            None if normalized.as_bytes().get(1) == Some(&b':') => (&normalized[..2], &normalized[2..]),
            None => ("", normalized.as_ref()),
        };
        if pattern.is_empty() {
            return Err(ERROR_FILE_NOT_FOUND);
        }
        let dir = match self.find(cwd, if dir.is_empty() { "." } else { dir }) {
            Ok(dir) if dir.dir => dir,
            Ok(_) | Err(_) => return Err(ERROR_PATH_NOT_FOUND),
        };
        let mut found = Vec::new();
        if dir.real != self.view.root() {
            for dots in [".", ".."] {
                if wildcard(pattern, dots) {
                    found.push(Found { name: dots.to_string(), dir: true, size: 0, read_only: false });
                }
            }
        }
        let mut names: Vec<String> = fs::read_dir(&dir.real)
            .map_err(|_| ERROR_PATH_NOT_FOUND)?
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| wildcard(pattern, name))
            .collect();
        names.sort();
        for name in names {
            let real = join(&dir.real, &name);
            if self.seen(&real) == Seen::Hidden {
                continue;
            }
            if let Some(node) = node_of(real) {
                found.push(Found {
                    read_only: node.read_only || !self.writable(&node.real),
                    name,
                    dir: node.dir,
                    size: node.size,
                });
            }
        }
        if found.is_empty() {
            return Err(ERROR_FILE_NOT_FOUND);
        }
        Ok(found)
    }

    /// `SetCurrentDirectoryW`: the real directory `path` names.
    pub fn change_dir(&self, cwd: &str, path: &str) -> Result<String, Fail> {
        let node = self.find(cwd, path)?;
        if !node.dir {
            return Err(ERROR_DIRECTORY);
        }
        Ok(node.real)
    }

    /// `GetFileAttributesW`: the Windows attribute bits, or why not.
    pub fn attributes(&self, cwd: &str, path: &str) -> Result<u32, Fail> {
        let node = self.find(cwd, path)?;
        let mut bits = if node.dir { 0x10 } else { 0x80 };
        if node.read_only || !self.writable(&node.real) {
            bits = (bits & !0x80) | 0x01;
            if node.dir {
                bits = 0x11;
            }
        }
        Ok(bits)
    }

    /// `DeleteFileW`.
    pub fn delete_file(&self, cwd: &str, path: &str) -> Result<(), Fail> {
        let node = self.find(cwd, path)?;
        if node.dir {
            return Err(ERROR_ACCESS_DENIED);
        }
        if !self.writable(&node.real) {
            return Err(ERROR_WRITE_PROTECT);
        }
        self.invalidate_parent(&node.real);
        fs::remove_file(&node.real).map_err(|e| code_of(&e))
    }

    /// `CreateDirectoryW`.
    pub fn create_dir(&self, cwd: &str, path: &str) -> Result<(), Fail> {
        let names = self.names(cwd, path)?;
        match self.walk(&names) {
            Ok(_) => return Err(ERROR_ALREADY_EXISTS),
            Err(ERROR_FILE_NOT_FOUND) => {}
            Err(code) => return Err(code),
        }
        let (name, dirs) = names.split_last().ok_or(ERROR_ACCESS_DENIED)?;
        let dir = self.walk(dirs)?;
        if !self.writable(&dir.real) {
            return Err(ERROR_WRITE_PROTECT);
        }
        self.invalidate_dir(&dir.real);
        fs::create_dir(join(&dir.real, name)).map_err(|e| code_of(&e))
    }

    /// `RemoveDirectoryW`.
    pub fn remove_dir(&self, cwd: &str, path: &str) -> Result<(), Fail> {
        let node = self.find(cwd, path)?;
        if !node.dir {
            return Err(ERROR_DIRECTORY);
        }
        if !self.writable(&node.real) {
            return Err(ERROR_WRITE_PROTECT);
        }
        self.invalidate_parent(&node.real);
        self.invalidate_dir(&node.real);
        fs::remove_dir(&node.real).map_err(|e| if e.raw_os_error() == Some(39) { ERROR_DIR_NOT_EMPTY } else { code_of(&e) })
    }

    /// `MoveFileW` / `MoveFileExW`.
    pub fn move_file(&self, cwd: &str, from: &str, to: &str, replace: bool) -> Result<(), Fail> {
        let src = self.find(cwd, from)?;
        if !self.writable(&src.real) {
            return Err(ERROR_WRITE_PROTECT);
        }
        let dst_names = self.names(cwd, to)?;
        let dst_existing = self.walk(&dst_names);
        let dst_real = match dst_existing {
            Ok(node) => {
                if !replace {
                    return Err(ERROR_ALREADY_EXISTS);
                }
                if !self.writable(&node.real) {
                    return Err(ERROR_WRITE_PROTECT);
                }
                node.real
            }
            Err(ERROR_FILE_NOT_FOUND) => {
                let (name, dirs) = dst_names.split_last().ok_or(ERROR_ACCESS_DENIED)?;
                let dir = self.walk(dirs)?;
                if !self.writable(&dir.real) {
                    return Err(ERROR_WRITE_PROTECT);
                }
                join(&dir.real, name)
            }
            Err(code) => return Err(code),
        };
        self.invalidate_parent(&src.real);
        self.invalidate_parent(&dst_real);
        self.invalidate_dir(&src.real);
        self.invalidate_dir(&dst_real);
        fs::rename(&src.real, &dst_real).map_err(|e| code_of(&e))
    }

    /// `CopyFileW`.
    pub fn copy_file(&self, cwd: &str, from: &str, to: &str, fail_if_exists: bool) -> Result<(), Fail> {
        let src = self.find(cwd, from)?;
        if src.dir {
            return Err(ERROR_ACCESS_DENIED);
        }
        let disp = if fail_if_exists { CREATE_NEW } else { CREATE_ALWAYS };
        let opened = self.open(cwd, to, true, disp)?;
        fs::copy(&src.real, &opened.real).map(|_| ()).map_err(|e| code_of(&e))
    }
}

/// The Windows error for what Linux said.
pub fn code_of(error: &std::io::Error) -> Fail {
    use std::io::ErrorKind::*;
    match error.kind() {
        NotFound => ERROR_FILE_NOT_FOUND,
        PermissionDenied => ERROR_ACCESS_DENIED,
        AlreadyExists => ERROR_ALREADY_EXISTS,
        InvalidInput => ERROR_INVALID_PARAMETER,
        _ => match error.raw_os_error() {
            Some(30) => ERROR_WRITE_PROTECT,
            Some(20) => ERROR_DIRECTORY,
            Some(39) => ERROR_DIR_NOT_EMPTY,
            Some(28) => 112, // ERROR_DISK_FULL
            _ => 31,         // ERROR_GEN_FAILURE
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use corrode_view::OPEN_EXISTING;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A fresh directory with `docs/Notes.txt`, `docs/sub/deep.txt`, `secret/key`
    /// and `app/`, under the temp directory.
    fn tree() -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!("verdigris-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("docs/sub")).unwrap();
        fs::create_dir_all(root.join("secret")).unwrap();
        fs::create_dir_all(root.join("app")).unwrap();
        fs::write(root.join("docs/Notes.txt"), "hello").unwrap();
        fs::write(root.join("docs/sub/deep.txt"), "deep").unwrap();
        fs::write(root.join("secret/key"), "k").unwrap();
        fs::canonicalize(root).unwrap()
    }

    fn names(found: Vec<Found>) -> Vec<String> {
        found.into_iter().map(|f| f.name).collect()
    }

    #[test]
    fn the_root_is_the_deepest_common_folder() {
        let t = tree();
        let view = HostView::new(&t.join("app"), false, &[(t.join("docs"), false)]);
        assert_eq!(view.view.root(), t.to_str().unwrap());
        // Only what is allowed shows; `secret` is not there.
        assert_eq!(names(view.search(t.to_str().unwrap(), "C:\\*").unwrap()), ["app", "docs"]);
    }

    #[test]
    fn names_match_without_regard_to_case_and_a_hidden_name_is_a_missing_one() {
        let t = tree();
        let view = HostView::new(&t.join("app"), false, &[(t.join("docs"), false)]);
        let cwd = view.home().to_string();
        assert!(view.find(&cwd, "C:\\DOCS\\notes.TXT").is_ok());
        assert!(view.find(&cwd, "c:/docs/sub/DEEP.txt").is_ok());
        assert_eq!(view.find(&cwd, "C:\\secret\\key").unwrap_err(), ERROR_PATH_NOT_FOUND);
        assert_eq!(view.find(&cwd, "C:\\secret").unwrap_err(), ERROR_FILE_NOT_FOUND);
        assert_eq!(view.find(&cwd, "C:\\nothing").unwrap_err(), ERROR_FILE_NOT_FOUND);
        assert_eq!(view.find(&cwd, "D:\\docs").unwrap_err(), ERROR_PATH_NOT_FOUND);
        // `..` climbs no higher than the root.
        assert!(view.find(&cwd, "..\\..\\..\\..\\docs\\Notes.txt").is_ok());
    }

    #[test]
    fn only_what_was_allowed_to_change_changes() {
        let t = tree();
        let view = HostView::new(&t.join("app"), true, &[(t.join("docs"), false)]);
        let cwd = view.home().to_string();
        // The program's own folder is read-write here: a new file can be made.
        let new = view.open(&cwd, "out.txt", true, CREATE_ALWAYS).unwrap();
        assert!(!new.existed);
        assert_eq!(new.real, t.join("app/out.txt"));
        // `docs` was read-only: not even a new name there.
        assert_eq!(view.open(&cwd, "C:\\docs\\new.txt", true, CREATE_ALWAYS).unwrap_err(), ERROR_WRITE_PROTECT);
        assert_eq!(view.open(&cwd, "C:\\docs\\notes.txt", true, OPEN_EXISTING).unwrap_err(), ERROR_WRITE_PROTECT);
        // Reading it is fine; a name that is outside is not there.
        assert!(view.open(&cwd, "C:\\docs\\notes.txt", false, OPEN_EXISTING).is_ok());
        assert_eq!(view.open(&cwd, "C:\\secret\\new", true, CREATE_ALWAYS).unwrap_err(), ERROR_PATH_NOT_FOUND);
        assert_eq!(view.open(&cwd, "C:\\docs\\notes.txt", false, CREATE_NEW).unwrap_err(), ERROR_FILE_EXISTS);
    }

    #[test]
    fn a_search_shows_dots_below_the_root_and_filters_by_pattern() {
        let t = tree();
        let view = HostView::new(&t.join("docs"), false, &[]);
        let cwd = view.home().to_string();
        assert_eq!(names(view.search(&cwd, "C:\\*").unwrap()), ["Notes.txt", "sub"]);
        assert_eq!(names(view.search(&cwd, "C:\\sub\\*").unwrap()), [".", "..", "deep.txt"]);
        assert_eq!(names(view.search(&cwd, "*.TXT").unwrap()), ["Notes.txt"]);
        assert_eq!(view.search(&cwd, "C:\\*.exe").unwrap_err(), ERROR_FILE_NOT_FOUND);
        assert_eq!(view.search(&cwd, "C:\\secret\\*").unwrap_err(), ERROR_PATH_NOT_FOUND);
    }

    #[test]
    fn paths_the_program_is_shown_never_name_where_the_view_sits() {
        let t = tree();
        let view = HostView::new(&t.join("docs/sub"), false, &[]);
        assert_eq!(view.windows_path(view.home()), "C:\\");
        assert_eq!(view.full_path(view.home(), "deep.txt").unwrap(), "C:\\deep.txt");
        assert_eq!(view.change_dir(view.home(), "C:\\").unwrap(), view.home());
    }

    #[test]
    fn delete_and_make_and_remove_follow_the_same_rules() {
        let t = tree();
        let view = HostView::new(&t.join("app"), true, &[(t.join("docs"), false)]);
        let cwd = view.home().to_string();
        view.create_dir(&cwd, "made").unwrap();
        assert_eq!(view.create_dir(&cwd, "made").unwrap_err(), ERROR_ALREADY_EXISTS);
        view.remove_dir(&cwd, "made").unwrap();
        assert_eq!(view.create_dir(&cwd, "C:\\docs\\made").unwrap_err(), ERROR_WRITE_PROTECT);
        assert_eq!(view.delete_file(&cwd, "C:\\docs\\notes.txt").unwrap_err(), ERROR_WRITE_PROTECT);
    }
}
