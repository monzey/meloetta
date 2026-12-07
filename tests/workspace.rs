use meloetta::{
    tracker::Ticket,
    workspace::{Workspaces, key},
};
use std::{os::unix::fs::symlink, path::Path, process::Command};
use tokio::sync::watch;

fn git(path: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {:?}: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn unsafe_identifiers_get_distinct_confined_paths() {
    assert_ne!(key("a/b"), key("a_b"));
    assert_ne!(key("a:b"), key("a/b"));
    assert!(!key("../").contains('/'));
    assert_ne!(key(".."), "..");
    assert_ne!(key(".meloetta-cleanup-A"), ".meloetta-cleanup-A");
}

#[tokio::test]
async fn refuses_symlinks_and_leaves_no_ready_copy_after_clone_failure() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    std::fs::create_dir(&source).unwrap();
    git(&source, &["init", "-q"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-qm",
            "test",
        ],
    );
    let root = dir.path().join("copies");
    let workspaces = Workspaces::new(&root, &source).unwrap();
    let ticket = Ticket {
        id: "1".into(),
        identifier: "T-1".into(),
        ..Ticket::default()
    };
    let path = workspaces.path(&ticket);
    let (_tx, mut stop) = watch::channel(false);
    symlink(&source, &path).unwrap();
    assert!(workspaces.prepare(&ticket, &mut stop).await.is_err());
    assert!(workspaces.cleanup(&ticket).is_err());
    assert!(source.join(".git").exists());
    std::fs::remove_file(&path).unwrap();
    std::fs::rename(&source, dir.path().join("moved")).unwrap();
    assert!(workspaces.prepare(&ticket, &mut stop).await.is_err());
    assert_eq!(std::fs::read_dir(root).unwrap().count(), 0);
}
