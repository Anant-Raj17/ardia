use std::collections::BTreeMap;
use std::fs::DirEntry;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ardia_fs::file_id::{self, FileId};

const MAX_WATCHED_ENTRIES: usize = 4096;

type Entries = BTreeMap<PathBuf, (u64, Option<SystemTime>, Option<FileId>)>;

pub(super) struct Seen {
    entries: Entries,
    whole: bool,
}

impl Seen {
    pub(super) fn at(root: &Path) -> Self {
        Self::of(root, std::fs::read_dir(root))
    }

    fn of<Listing>(root: &Path, listing: io::Result<Listing>) -> Self
    where
        Listing: IntoIterator<Item = io::Result<DirEntry>>,
    {
        let mut seen = Self {
            entries: Entries::new(),
            whole: true,
        };
        seen.note(root.to_path_buf());
        match listing {
            Ok(entries) => {
                for entry in entries.into_iter().take(MAX_WATCHED_ENTRIES) {
                    match entry {
                        Ok(entry) => seen.note(entry.path()),
                        Err(problem) => seen.whole &= is_absence(&problem),
                    }
                }
            }
            Err(problem) => seen.whole &= is_absence(&problem),
        }
        seen
    }

    fn note(&mut self, path: PathBuf) {
        match file_id::entry(&path) {
            Ok((meta, id)) => {
                let stamp = (meta.len(), meta.modified().ok(), id);
                self.entries.insert(path, stamp);
            }
            Err(problem) => self.whole &= is_absence(&problem),
        }
    }

    pub(super) fn whole(&self) -> bool {
        self.whole
    }
}

#[derive(Default)]
pub(super) struct Watched(Entries);

impl Watched {
    pub(super) fn starting_at(seen: Seen) -> Self {
        Self(seen.entries)
    }

    pub(super) fn update(
        &mut self,
        seen: Seen,
        is_gone: impl Fn(&Path) -> bool,
    ) -> Vec<(PathBuf, &'static str)> {
        let mut now = seen.entries;
        if !seen.whole {
            for (path, stamp) in &self.0 {
                if !now.contains_key(path) && !is_gone(path) {
                    now.insert(path.clone(), *stamp);
                }
            }
        }
        let changed = changes(&self.0, &now);
        self.0 = now;
        changed
    }
}

pub(super) fn is_gone(path: &Path) -> bool {
    file_id::entry(path).is_err_and(|problem| is_absence(&problem))
}

fn is_absence(problem: &io::Error) -> bool {
    use io::ErrorKind::{NotADirectory, NotFound};
    matches!(problem.kind(), NotFound | NotADirectory)
}

fn changes(before: &Entries, after: &Entries) -> Vec<(PathBuf, &'static str)> {
    let mut out = Vec::new();
    for (path, stamp) in after {
        match before.get(path) {
            None => out.push((path.clone(), "created")),
            Some(old) if old != stamp => out.push((path.clone(), "modified")),
            Some(_) => {}
        }
    }
    for path in before.keys() {
        if !after.contains_key(path) {
            out.push((path.clone(), "removed"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn whole(root: &Path) -> Seen {
        let seen = Seen::at(root);
        assert!(seen.whole());
        seen
    }

    fn broken<T>() -> io::Result<T> {
        Err(io::Error::other("read failed"))
    }

    fn unreadable(root: &Path) -> Seen {
        Seen::of(root, broken::<std::fs::ReadDir>())
    }

    fn named(changed: Vec<(PathBuf, &'static str)>, root: &Path) -> Vec<(String, &'static str)> {
        changed
            .into_iter()
            .filter(|(path, _)| path != root)
            .map(|(path, kind)| {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                (name, kind)
            })
            .collect()
    }

    #[test]
    fn created_modified_and_removed_entries_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let (root, file) = (dir.path(), dir.path().join("x"));
        let mut watched = Watched::starting_at(whole(root));
        let mut next = || named(watched.update(whole(root), is_gone), root);
        std::fs::write(&file, "1").unwrap();
        assert_eq!(next(), [("x".to_owned(), "created")]);
        std::fs::write(&file, "longer").unwrap();
        assert_eq!(next(), [("x".to_owned(), "modified")]);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(next(), [("x".to_owned(), "removed")]);
    }

    #[test]
    fn a_replaced_entry_is_modified_at_the_same_length_and_times() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir_in(dir.path().parent().unwrap()).unwrap();
        let [file, other] = [&dir, &outside].map(|at| at.path().join("x"));
        std::fs::write(&file, "three").unwrap();
        std::fs::write(&other, "seven").unwrap();
        file_id::give_the_same_times([&file, &other]);
        let roots = [dir.path(), file.as_path()];
        let mut watched = roots.map(|root| Watched::starting_at(whole(root)));
        for (watched, root) in watched.iter_mut().zip(roots) {
            assert_eq!(watched.update(whole(root), is_gone), []);
        }
        std::fs::rename(&other, &file).unwrap();
        for (watched, root) in watched.iter_mut().zip(roots) {
            let changed = watched.update(whole(root), is_gone);
            assert!(changed.contains(&(file.clone(), "modified")));
        }
    }

    #[test]
    fn a_folder_that_cant_be_read_for_a_moment_keeps_its_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for name in ["kept", "removed"] {
            std::fs::write(root.join(name), name).unwrap();
        }
        let list = || std::fs::read_dir(root).unwrap();
        let halfway = || Seen::of(root, Ok(list().take(0).chain([broken()])));
        let after_the_error = || Seen::of(root, Ok([broken()].into_iter().chain(list())));
        let mut watched = Watched::starting_at(whole(root));
        for short in [unreadable(root), halfway(), after_the_error()] {
            assert!(!short.whole());
            assert_eq!(named(watched.update(short, is_gone), root), []);
        }
        std::fs::remove_file(root.join("removed")).unwrap();
        std::fs::write(root.join("new"), "new").unwrap();
        let removed = [("removed".to_owned(), "removed")];
        assert_eq!(
            named(watched.update(unreadable(root), is_gone), root),
            removed
        );
        let created = [("new".to_owned(), "created")];
        assert_eq!(named(watched.update(whole(root), is_gone), root), created);
    }

    #[test]
    fn an_entry_that_can_never_be_read_doesnt_hide_the_others() {
        let path = |name: &str| PathBuf::from(name);
        let seen = |names: &[&str]| Seen {
            entries: names
                .iter()
                .map(|name| (path(name), (0, None, None)))
                .collect(),
            whole: false,
        };
        let mut watched = Watched::starting_at(seen(&["a"]));
        let created = watched.update(seen(&["a", "b"]), |_| false);
        assert_eq!(created, [(path("b"), "created")]);
        let removed = watched.update(seen(&["b"]), |gone| gone == path("a"));
        assert_eq!(removed, [(path("a"), "removed")]);
    }

    #[test]
    fn a_removed_root_is_a_whole_read_and_takes_its_files_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("x"), "1").unwrap();
        let mut watched = Watched::starting_at(whole(&root));
        std::fs::remove_dir_all(&root).unwrap();
        let removed = watched.update(whole(&root), is_gone);
        assert_eq!(
            removed,
            [(root.clone(), "removed"), (root.join("x"), "removed")]
        );
    }

    #[test]
    fn a_plugin_that_follows_the_events_never_loses_a_file_in_any_order_of_changes_and_short_reads()
    {
        const STEPS: [&str; 7] = [
            "add a",
            "add b",
            "drop a",
            "drop b",
            "read whole",
            "read none",
            "read half",
        ];
        const LENGTH: u32 = 5;
        let path = |name: &str| PathBuf::from(name);
        let seen = |disk: &BTreeSet<&str>, step: &str| {
            let shown = disk.iter().filter(|name| match step {
                "read whole" => true,
                "read half" => **name == "a",
                _ => false,
            });
            Seen {
                entries: shown.map(|name| (path(name), (0, None, None))).collect(),
                whole: step == "read whole",
            }
        };
        for start in ["read whole", "read none", "read half"] {
            for order in 0..STEPS.len().pow(LENGTH) {
                let mut disk = BTreeSet::from(["a"]);
                let mut watched = Watched::starting_at(seen(&disk, start));
                let mut plugin: BTreeSet<PathBuf> = watched.0.keys().cloned().collect();
                let mut left = order;
                for _ in 0..LENGTH {
                    let step = STEPS[left % STEPS.len()];
                    left /= STEPS.len();
                    match step {
                        "add a" | "add b" => {
                            disk.insert(&step[4..]);
                        }
                        "drop a" | "drop b" => {
                            disk.remove(&step[5..]);
                        }
                        _ => {
                            let on_disk = |path: &Path| disk.contains(path.to_str().unwrap());
                            let mut kept = plugin.clone();
                            kept.retain(|path| on_disk(path));
                            for (path, kind) in
                                watched.update(seen(&disk, step), |path| !on_disk(path))
                            {
                                let news = match kind {
                                    "created" => plugin.insert(path),
                                    _ => plugin.remove(&path),
                                };
                                assert!(news, "{start}, {order}: told twice");
                            }
                            assert!(plugin.is_superset(&kept), "{start}, {order}: lost a file");
                            let on_disk = plugin.iter().filter(|path| on_disk(path)).count();
                            assert_eq!(
                                on_disk,
                                plugin.len(),
                                "{start}, {order}: kept a removed file"
                            );
                            let all = step != "read whole" || on_disk == disk.len();
                            assert!(all, "{start}, {order}: missed a file");
                        }
                    }
                }
            }
        }
    }
}
