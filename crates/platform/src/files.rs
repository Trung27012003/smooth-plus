//! On-demand, cancellable filename search. No external service, index or file-content reads.
use smooth_core::search::fold;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub folder: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Update {
    pub hits: Vec<Hit>,
    pub visited: u64,
    pub skipped: u64,
    pub finished: bool,
    pub limited: bool,
}

/// Search personal folders first, then other local/removable drives, and the system drive last.
/// Network shares are not crawled automatically: one unavailable server must not hold up local files.
pub fn roots() -> Vec<PathBuf> {
    let mut roots = vec![];
    if let Some(home) = std::env::var_os("USERPROFILE").filter(|p| !p.is_empty()) {
        roots.push(PathBuf::from(home));
    }
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_lowercase();
    let mut drives: Vec<_> = crate::stats::local().into_iter().map(|letter| format!("{letter}:\\")).collect();
    drives.sort_by_key(|p| p.to_lowercase().starts_with(&system));
    roots.extend(drives.into_iter().map(PathBuf::from));
    roots
}

fn folded(s: &str) -> String {
    s.chars().map(fold).collect()
}

/// Emit cumulative snapshots while scanning. Cancellation is checked between every entry and
/// directory. Access-denied/offline entries are skipped, never opened with elevated privileges.
/// Directory links are not followed, so junctions cannot form cycles or escape the selected roots.
pub fn scan(query: &str, roots: &[PathBuf], max: usize, current: impl Fn() -> bool, mut emit: impl FnMut(Update)) {
    let words: Vec<String> = query.split_whitespace().map(folded).collect();
    if words.is_empty() || max == 0 || !current() {
        return;
    }
    let match_path = query.contains(['\\', '/']);
    let mut update = Update::default();
    let mut sent = Instant::now();
    let mut found = HashSet::new();
    let mut completed: Vec<PathBuf> = vec![];
    emit(update.clone());
    for root in roots {
        if !current() {
            return;
        }
        if completed.iter().any(|p| root.starts_with(p)) {
            continue;
        }
        let mut queue = VecDeque::from([root.clone()]);
        while let Some(dir) = queue.pop_front() {
            if !current() {
                return;
            }
            if completed.iter().any(|p| dir.starts_with(p)) {
                continue;
            }
            let entries = match std::fs::read_dir(&dir) {
                Ok(entries) => entries,
                Err(_) => {
                    update.skipped += 1;
                    continue;
                }
            };
            for entry in entries {
                if !current() {
                    return;
                }
                let Ok(entry) = entry else {
                    update.skipped += 1;
                    continue;
                };
                update.visited += 1;
                let Ok(kind) = entry.file_type() else {
                    update.skipped += 1;
                    continue;
                };
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                let text = folded(if match_path { path.to_str().unwrap_or(&name) } else { &name });
                if words.iter().all(|word| text.contains(word)) {
                    let display = path.to_string_lossy().into_owned();
                    if found.insert(display.to_lowercase()) {
                        update.hits.push(Hit { name, path: display, folder: kind.is_dir() });
                        if update.hits.len() >= max {
                            update.limited = true;
                            update.finished = true;
                            if current() {
                                emit(update);
                            }
                            return;
                        }
                    }
                }
                if kind.is_dir() && !kind.is_symlink() {
                    queue.push_back(path);
                } else if kind.is_symlink() {
                    update.skipped += 1;
                }
                if sent.elapsed() >= Duration::from_millis(250) {
                    emit(update.clone());
                    sent = Instant::now();
                }
            }
        }
        completed.push(root.clone());
    }
    if current() {
        update.finished = true;
        emit(update);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Tree(PathBuf);
    impl Tree {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("smooth-file-search-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            std::fs::create_dir_all(&root).unwrap();
            Self(root)
        }
        fn file(&self, name: &str) {
            let path = self.0.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"contents are never searched").unwrap();
        }
    }
    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn run(query: &str, roots: &[PathBuf], max: usize) -> Update {
        let mut last = Update::default();
        scan(query, roots, max, || true, |u| last = u);
        last
    }
    #[test]
    fn finds_unindexed_nested_files_and_folders_without_reading_contents() {
        let tree = Tree::new();
        tree.file("nested/deep/Hóa đơn tháng 12.pdf");
        tree.file("nested/unrelated.txt");
        let u = run("hoa don 12", std::slice::from_ref(&tree.0), 50);
        assert!(u.finished);
        assert_eq!(u.hits.len(), 1);
        assert!(u.hits[0].name.ends_with(".pdf"));
        assert!(run("contents are never searched", std::slice::from_ref(&tree.0), 50).hits.is_empty());
        let dirs = run("nested", std::slice::from_ref(&tree.0), 50);
        assert_eq!(dirs.hits.len(), 1);
        assert!(dirs.hits[0].folder);
    }
    #[test]
    fn overlapping_roots_do_not_duplicate_results() {
        let tree = Tree::new();
        tree.file("nested/report.txt");
        let u = run("report", &[tree.0.join("nested"), tree.0.clone(), tree.0.clone()], 50);
        assert_eq!(u.hits.len(), 1);
    }
    #[test]
    fn cancellation_stops_without_a_finished_or_stale_snapshot() {
        let tree = Tree::new();
        tree.file("report.txt");
        let calls = std::cell::Cell::new(0);
        let mut snapshots = vec![];
        scan(
            "report",
            std::slice::from_ref(&tree.0),
            50,
            || {
                calls.set(calls.get() + 1);
                calls.get() < 3
            },
            |u| snapshots.push(u),
        );
        assert!(snapshots.iter().all(|u| !u.finished));
        assert!(snapshots.iter().all(|u| u.hits.is_empty()));
    }
    #[test]
    fn result_limit_and_unreadable_roots_are_reported() {
        let tree = Tree::new();
        tree.file("report-a.txt");
        tree.file("report-b.txt");
        let u = run("report", std::slice::from_ref(&tree.0), 1);
        assert!(u.finished && u.limited);
        assert_eq!(u.hits.len(), 1);
        let u = run("report", &[tree.0.join("missing"), tree.0.clone()], 50);
        assert_eq!(u.skipped, 1);
        assert_eq!(u.hits.len(), 2);
    }
}
