use super::sandbox;
use crate::adapters::RealFs;
use deleste_core::ports::{EntryKind, Fs};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

#[test]
fn size_counts_blocks_and_skips_links() {
    let (_keep, root) = sandbox();
    fs::write(root.join("one"), vec![1u8; 10_000]).expect("write");
    fs::create_dir(root.join("sub")).expect("mkdir");
    fs::write(root.join("sub/two"), vec![1u8; 10_000]).expect("write");
    fs::hard_link(root.join("one"), root.join("same")).expect("link");
    let outside = tempfile::tempdir().expect("temp dir");
    fs::write(outside.path().join("big"), vec![1u8; 1_000_000]).expect("write");
    symlink(outside.path(), root.join("away")).expect("symlink");

    let size = RealFs::new(&root).size(&root);
    assert!((20_000..200_000).contains(&size), "{size}");
}

#[test]
fn list_reports_kinds_without_following_links() {
    let (_keep, root) = sandbox();
    fs::write(root.join("file"), b"x").expect("write");
    fs::create_dir(root.join("dir")).expect("mkdir");
    symlink(root.join("dir"), root.join("link")).expect("symlink");
    let fs_ = RealFs::new(&root);
    let kinds: Vec<_> = fs_
        .list(&root)
        .into_iter()
        .map(|e| (e.name, e.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("dir".into(), EntryKind::Dir),
            ("file".into(), EntryKind::File),
            ("link".into(), EntryKind::Symlink)
        ]
    );
    assert_eq!(fs_.kind(&root.join("link")), Some(EntryKind::Symlink));
    assert_eq!(fs_.kind(&root.join("missing")), None);
    assert!(fs_.list(&root.join("missing")).is_empty());
}

#[test]
fn missing_means_certainly_not_there() {
    use std::os::unix::fs::PermissionsExt;
    let (_keep, root) = sandbox();
    let locked = root.join("locked");
    fs::create_dir_all(locked.join("project")).expect("mkdir");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");
    let fs_ = RealFs::new(&root);
    let hidden = fs_.is_missing(&locked.join("project"));
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert!(!hidden, "a folder we may not look into is not missing");
    assert!(fs_.is_missing(&root.join("nope")));
    assert!(!fs_.is_missing(&root));
}

#[test]
fn newest_change_looks_deep_but_not_into_skipped_folders_or_links() {
    let (_keep, root) = sandbox();
    let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    let age = |path: &Path| {
        fs::File::open(path)
            .and_then(|f| f.set_modified(old))
            .expect("set time")
    };
    fs::create_dir_all(root.join("src/deep")).expect("mkdir");
    fs::create_dir_all(root.join("node_modules")).expect("mkdir");
    fs::write(root.join("src/deep/a.ts"), b"x").expect("write");
    fs::write(root.join("node_modules/fresh.js"), b"x").expect("write");
    for dir in ["src/deep/a.ts", "src/deep", "src", "."] {
        age(&root.join(dir));
    }
    let fs_ = RealFs::new(&root);
    let skip = [root.join("node_modules")];
    assert_eq!(fs_.newest_change(&root, &skip), Some(1_000_000_000));
    assert!(fs_
        .newest_change(&root, &[])
        .is_some_and(|t| t > 1_700_000_000));
    fs::write(root.join("src/deep/b.ts"), b"x").expect("write");
    assert!(fs_
        .newest_change(&root, &skip)
        .is_some_and(|t| t > 1_700_000_000));
    assert_eq!(fs_.newest_change(&root.join("missing"), &[]), None);
}

#[test]
fn head_and_tail_read_the_edges() {
    let (_keep, root) = sandbox();
    fs::write(root.join("f"), b"0123456789").expect("write");
    symlink(root.join("f"), root.join("l")).expect("symlink");
    let fs_ = RealFs::new(&root);
    assert_eq!(fs_.head(&root.join("f"), 3), b"012");
    assert_eq!(fs_.tail(&root.join("f"), 3), b"789");
    assert_eq!(fs_.tail(&root.join("f"), 99), b"0123456789");
    assert!(fs_.head(&root.join("l"), 3).is_empty());
    assert!(fs_.head(&root, 3).is_empty());
}
