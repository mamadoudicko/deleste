use super::sandbox;
use crate::adapters::RealGit;
use deleste_core::ports::Git;
use std::fs;
use std::process::Command;

#[test]
fn git_confirms_only_ignored_folders_with_nothing_tracked() {
    let (_keep, root) = sandbox();
    let git = |args: &[&str]| {
        let ok = Command::new("/usr/bin/git")
            .arg("-C")
            .arg(&root)
            .args(args)
            .output()
            .expect("git")
            .status
            .success();
        assert!(ok, "git {args:?}");
    };
    git(&["init", "-q"]);
    fs::write(root.join(".gitignore"), "node_modules\nvendor\n").expect("write");
    for dir in ["node_modules", "vendor", "src"] {
        fs::create_dir(root.join(dir)).expect("mkdir");
        fs::write(root.join(dir).join("f"), b"x").expect("write");
    }
    // Ignored by name, yet committed: this folder is someone's work.
    git(&["add", "-f", "vendor/f", "src/f"]);

    assert!(RealGit.ignored_and_untracked(&root, &root.join("node_modules")));
    assert!(!RealGit.ignored_and_untracked(&root, &root.join("vendor")));
    assert!(!RealGit.ignored_and_untracked(&root, &root.join("src")));
    let (_keep2, plain) = sandbox();
    fs::create_dir(plain.join("node_modules")).expect("mkdir");
    assert!(!RealGit.ignored_and_untracked(&plain, &plain.join("node_modules")));

    // Staged but never committed counts as uncommitted; so does a new file.
    assert_eq!(RealGit.uncommitted(&root), Some(true));
    git(&["add", ".gitignore"]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.invalid",
        "commit",
        "-qm",
        "x",
    ]);
    // Ignored files alone don't count.
    assert_eq!(RealGit.uncommitted(&root), Some(false));
    fs::write(root.join("new.txt"), b"x").expect("write");
    assert_eq!(RealGit.uncommitted(&root), Some(true));
    // Outside a repository git can't say.
    assert_eq!(RealGit.uncommitted(&plain), None);

    // No remote has the commit, so it exists on this Mac only.
    assert_eq!(RealGit.unpushed(&root), Some(true));
    assert_eq!(RealGit.unpushed(&plain), None);
}

#[test]
fn git_forgets_a_deleted_work_copy_and_keeps_the_ones_still_there() {
    let (_keep, root) = sandbox();
    let git = |args: &[&str]| {
        let done = Command::new("/usr/bin/git")
            .arg("-C")
            .arg(&root)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .output()
            .expect("git");
        assert!(done.status.success(), "git {args:?}");
        String::from_utf8_lossy(&done.stdout).into_owned()
    };
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "x"]);
    git(&["worktree", "add", "-q", "-b", "gone", "gone"]);
    git(&["worktree", "add", "-q", "-b", "kept", "kept"]);
    fs::remove_dir_all(root.join("gone")).expect("remove");

    RealGit::forget_deleted_worktrees(&root);

    let listed = git(&["worktree", "list"]);
    assert!(!listed.contains("gone"), "{listed}");
    assert!(listed.contains("kept"), "{listed}");
    assert!(root.join("kept/.git").exists());
    // The branch of the deleted work copy is still in the repository.
    assert!(git(&["branch", "--list", "gone"]).contains("gone"));
}
