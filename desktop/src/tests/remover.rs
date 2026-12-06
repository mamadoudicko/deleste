use super::{allowed, sandbox};
use crate::adapters::RealRemover;
use deleste_core::ports::Remover;
use std::fs;
use std::os::unix::fs::symlink;

#[test]
fn delete_removes_a_folder_but_not_what_its_links_point_to() {
    let (_keep, root) = sandbox();
    let outside = tempfile::tempdir().expect("temp dir");
    fs::write(outside.path().join("precious"), b"keep me").expect("write");
    let deps = root.join("node_modules");
    fs::create_dir_all(deps.join("pkg")).expect("mkdir");
    fs::write(deps.join("pkg/index.js"), b"x").expect("write");
    symlink(outside.path(), deps.join("linked")).expect("symlink");

    RealRemover.delete(&allowed(&deps, &root)).expect("delete");
    assert!(!deps.exists());
    assert!(outside.path().join("precious").exists());
}

#[test]
fn delete_refuses_links_and_removes_single_files() {
    let (_keep, root) = sandbox();
    let outside = tempfile::tempdir().expect("temp dir");
    fs::write(outside.path().join("precious"), b"keep me").expect("write");
    symlink(outside.path(), root.join("link")).expect("symlink");
    fs::write(root.join("file"), b"x").expect("write");

    assert!(RealRemover
        .delete(&allowed(&root.join("link"), &root))
        .is_err());
    assert!(RealRemover
        .trash(&allowed(&root.join("link"), &root))
        .is_err());
    assert!(RealRemover
        .delete(&allowed(&root.join("missing"), &root))
        .is_err());
    assert!(outside.path().join("precious").exists());
    RealRemover
        .delete(&allowed(&root.join("file"), &root))
        .expect("delete a file");
    assert!(!root.join("file").exists());
    assert!(root.join("link").symlink_metadata().is_ok());
}
