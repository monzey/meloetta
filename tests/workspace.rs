use meloetta::{
    tracker::Ticket,
    workspace::{MAX_GIT_COMMITS, MAX_GIT_FILES, Workspaces, key},
};
use std::{
    ffi::OsStr,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::Command,
    time::Duration,
};
use tokio::{process::Command as AsyncCommand, sync::watch, time};

fn git(path: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(path)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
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

fn init_source(source: &Path) {
    fs::create_dir(source).unwrap();
    git(source, &["init", "-q"]);
    git(
        source,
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
}

fn write_workflow(path: &Path, root: &str, source: &str) {
    let root = serde_json::to_string(root).unwrap();
    let source = serde_json::to_string(source).unwrap();
    fs::write(
        path,
        format!(
            "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $MELOETTA_TEST_TRACKER_TOKEN\n  required_labels: [meloetta]\nworkspace:\n  root: {root}\n  source: {source}\n---\n"
        ),
    )
    .unwrap();
}

fn meloetta(cwd: &Path, workflow_path: Option<&Path>) -> AsyncCommand {
    let mut command = AsyncCommand::new(env!("CARGO_BIN_EXE_meloetta"));
    command
        .current_dir(cwd)
        .env("MELOETTA_TEST_TRACKER_TOKEN", "test-token")
        .env("HTTPS_PROXY", "http://127.0.0.1:0")
        .env_remove("https_proxy")
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .kill_on_drop(true);
    if let Some(path) = workflow_path {
        command.arg("--workflow").arg(path);
    }
    command
}

async fn assert_root_created(command: &mut AsyncCommand, root: &Path) {
    let mut child = command.spawn().unwrap();
    time::timeout(Duration::from_secs(3), async {
        while !root.is_dir() {
            assert!(
                child.try_wait().unwrap().is_none(),
                "Meloetta exited before creating {}",
                root.display()
            );
            time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("Meloetta did not create {}", root.display()));
    child.kill().await.unwrap();
}

#[tokio::test]
async fn cli_resolves_relative_roots_from_the_selected_workflow() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().join("launch");
    let config = dir.path().join("config");
    fs::create_dir(&cwd).unwrap();
    fs::create_dir(&config).unwrap();
    init_source(&cwd.join("source"));

    let workflow_path = config.join("WORKFLOW.md");
    for (path, root) in [
        (Path::new("../config/WORKFLOW.md"), "relative-selection"),
        (workflow_path.as_path(), "absolute-selection"),
    ] {
        write_workflow(&workflow_path, root, "source");
        assert_root_created(&mut meloetta(&cwd, Some(path)), &config.join(root)).await;
        assert!(!cwd.join(root).exists());
    }

    write_workflow(&cwd.join("WORKFLOW.md"), "default-selection", "source");
    assert_root_created(&mut meloetta(&cwd, None), &cwd.join("default-selection")).await;

    let absolute = dir.path().join("absolute-root");
    write_workflow(&workflow_path, absolute.to_str().unwrap(), "source");
    assert_root_created(&mut meloetta(&cwd, Some(&workflow_path)), &absolute).await;
}

#[tokio::test]
async fn cli_expands_local_workspace_paths_before_anchoring() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().join("launch");
    let config = dir.path().join("config");
    fs::create_dir(&cwd).unwrap();
    fs::create_dir(&config).unwrap();
    init_source(&cwd.join("source"));
    let workflow_path = config.join("WORKFLOW.md");

    for (root, source, variable, expected) in [
        (
            "~/tilde-root",
            "~/source",
            cwd.as_os_str(),
            cwd.join("tilde-root"),
        ),
        (
            "$MELOETTA_TEST_PATH/absolute-root",
            "$MELOETTA_TEST_PATH/source",
            cwd.as_os_str(),
            cwd.join("absolute-root"),
        ),
        (
            "$MELOETTA_TEST_PATH/expanded-home",
            "$MELOETTA_TEST_PATH/source",
            OsStr::new("~"),
            cwd.join("expanded-home"),
        ),
        (
            "$MELOETTA_TEST_PATH/$MELOETTA_TEST_DIRECTORY",
            "source",
            OsStr::new("relative-base"),
            config.join("relative-base/copies"),
        ),
    ] {
        write_workflow(&workflow_path, root, source);
        let mut command = meloetta(&cwd, Some(&workflow_path));
        command
            .env("HOME", &cwd)
            .env("MELOETTA_TEST_PATH", variable)
            .env("MELOETTA_TEST_DIRECTORY", "copies");
        assert_root_created(&mut command, &expected).await;
    }
}

#[tokio::test]
async fn cli_rejects_missing_references_and_unsafe_expanded_roots() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let config = cwd.join("config");
    let source = cwd.join("source");
    fs::create_dir(&config).unwrap();
    init_source(&source);
    symlink(cwd, config.join("link")).unwrap();
    let shared = config.join("shared");
    fs::create_dir(&shared).unwrap();
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o770)).unwrap();
    let workflow_path = config.join("WORKFLOW.md");

    for (root, repository, variable, reason) in [
        (
            "",
            "source",
            None,
            "workspace.root requires a nonempty path",
        ),
        (
            "copies",
            "",
            None,
            "workspace.source requires a nonempty path",
        ),
        (
            "$MELOETTA_TEST_PATH",
            "source",
            None,
            "workspace.root references unset or empty",
        ),
        (
            "copies",
            "$MELOETTA_TEST_PATH",
            Some(""),
            "workspace.source references unset or empty",
        ),
        (
            "$MELOETTA_TEST_PATH",
            "source",
            Some("nested/../escaped"),
            "workspace root contains a parent component",
        ),
        (
            "$MELOETTA_TEST_PATH",
            "source",
            Some("link/escaped"),
            "symlink in workspace path",
        ),
        (
            "$MELOETTA_TEST_PATH/nested",
            "source",
            Some(source.to_str().unwrap()),
            "workspace root overlaps source",
        ),
        (
            "$MELOETTA_TEST_PATH",
            "source",
            Some("shared"),
            "workspace root is writable by other users",
        ),
    ] {
        write_workflow(&workflow_path, root, repository);
        let mut command = meloetta(cwd, Some(&workflow_path));
        if let Some(value) = variable {
            command.env("MELOETTA_TEST_PATH", value);
        } else {
            command.env_remove("MELOETTA_TEST_PATH");
        }
        let output = time::timeout(Duration::from_secs(3), command.output())
            .await
            .unwrap_or_else(|_| panic!("Meloetta started despite the expected error: {reason}"))
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && stderr.contains(reason),
            "{stderr}"
        );
    }

    assert!(!config.join("copies").exists());
    assert!(!cwd.join("escaped").exists());
    assert!(!config.join("escaped").exists());
    assert!(!source.join("nested").exists());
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
    init_source(&source);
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

fn git_commit(path: &Path, message: &str) {
    git(
        path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            message,
        ],
    );
}

#[tokio::test]
async fn git_overview_reads_branch_commits_files_safely_and_handles_absent_or_cleaned_copy() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    init_source(&source);
    fs::write(source.join("tracked.txt"), "line1\nline2\n").unwrap();
    fs::write(source.join("removed.txt"), "bye\n").unwrap();
    git(&source, &["add", "tracked.txt", "removed.txt"]);
    git_commit(&source, "seed files");

    let root = dir.path().join("copies");
    let workspaces = Workspaces::new(&root, &source).unwrap();
    let ticket = Ticket {
        id: "40".into(),
        identifier: "GH-40".into(),
        ..Ticket::default()
    };

    // Absent copy returns None without error
    assert!(workspaces.git_overview(&ticket.id, &ticket.identifier).await.is_none());

    let (_tx, mut stop) = watch::channel(false);
    let copy = workspaces.prepare(&ticket, &mut stop).await.unwrap();

    // Create a local branch and 2 commits ahead of origin/HEAD
    git(&copy, &["checkout", "-qb", "meloetta/GH-40"]);
    fs::write(copy.join("ahead1.txt"), "one\n").unwrap();
    git(&copy, &["add", "ahead1.txt"]);
    git_commit(&copy, "feat: first local commit");
    fs::write(copy.join("ahead2.txt"), "two\n").unwrap();
    git(&copy, &["add", "ahead2.txt"]);
    git_commit(&copy, "fix: second local commit");

    // Make working tree changes (modified, added, deleted, untracked)
    fs::write(copy.join("tracked.txt"), "line1\nchanged\nextra\n").unwrap();
    fs::write(copy.join("staged.txt"), "new staged\n").unwrap();
    git(&copy, &["add", "staged.txt"]);
    fs::remove_file(copy.join("removed.txt")).unwrap();
    fs::write(copy.join("untracked.txt"), "untracked\n").unwrap();

    // Plant an executable hook and repo-local fsmonitor/diff config AFTER setup
    // to verify git_overview never executes repository hooks or external helpers.
    let hook_marker = dir.path().join("hook-ran");
    let hook = copy.join(".git/hooks/fsmonitor-watchman");
    fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", hook_marker.display())).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    git(
        &copy,
        &[
            "config",
            "core.fsmonitor",
            &format!("touch '{}'", hook_marker.display()),
        ],
    );
    git(
        &copy,
        &[
            "config",
            "diff.external",
            &format!("touch '{}'", hook_marker.display()),
        ],
    );

    let overview = workspaces
        .git_overview(&ticket.id, &ticket.identifier)
        .await
        .expect("git overview for prepared copy");
    assert_eq!(overview.branch.as_deref(), Some("meloetta/GH-40"));
    assert_eq!(overview.head_sha.len(), 40);
    assert!(!overview.head_short_sha.is_empty());
    assert!(overview.base_ref.is_some());
    assert_eq!(overview.commits_ahead_total, 2);
    assert_eq!(overview.commits_ahead.len(), 2);
    assert_eq!(overview.commits_ahead[0].subject, "fix: second local commit");
    assert_eq!(overview.commits_ahead[1].subject, "feat: first local commit");
    assert!(overview.dirty);
    assert_eq!(overview.files_total, 4);
    for file in &overview.files {
        assert!(!file.path.starts_with('/'), "must be relative: {}", file.path);
        assert!(!file.path.contains(".."), "must stay in copy: {}", file.path);
    }
    let find_file = |name: &str| overview.files.iter().find(|f| f.path == name).unwrap();
    assert_eq!(find_file("tracked.txt").status, "modified");
    assert_eq!(find_file("tracked.txt").additions, Some(2));
    assert_eq!(find_file("tracked.txt").deletions, Some(1));
    assert_eq!(find_file("staged.txt").status, "added");
    assert_eq!(find_file("removed.txt").status, "deleted");
    assert_eq!(find_file("untracked.txt").status, "untracked");
    assert!(!hook_marker.exists());
    assert!(!copy.join(".git/index.lock").exists());

    // Wrong owner returns None
    assert!(workspaces.git_overview("other-id", &ticket.identifier).await.is_none());

    // Detached HEAD reports branch: None while keeping SHA
    git(
        &copy,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "checkout",
            "--detach",
            "-q",
            "HEAD",
        ],
    );
    let detached = workspaces
        .git_overview(&ticket.id, &ticket.identifier)
        .await
        .unwrap();
    assert_eq!(detached.branch, None);
    assert_eq!(detached.head_sha, overview.head_sha);
    assert!(!hook_marker.exists());

    // Cleaned copy returns None
    workspaces.cleanup(&ticket).unwrap();
    assert!(workspaces.git_overview(&ticket.id, &ticket.identifier).await.is_none());
}

#[tokio::test]
async fn git_overview_bounds_commits_and_files() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    init_source(&source);
    let root = dir.path().join("copies");
    let workspaces = Workspaces::new(&root, &source).unwrap();
    let ticket = Ticket {
        id: "41".into(),
        identifier: "GH-41".into(),
        ..Ticket::default()
    };
    let (_tx, mut stop) = watch::channel(false);
    let copy = workspaces.prepare(&ticket, &mut stop).await.unwrap();

    for i in 0..(MAX_GIT_COMMITS + 5) {
        let name = format!("commit_{i:02}.txt");
        fs::write(copy.join(&name), format!("{i}\n")).unwrap();
        git(&copy, &["add", &name]);
        git_commit(&copy, &format!("commit #{i}"));
    }
    for i in 0..(MAX_GIT_FILES + 5) {
        fs::write(copy.join(format!("dirty_{i:02}.txt")), "x\n").unwrap();
    }

    let overview = workspaces
        .git_overview(&ticket.id, &ticket.identifier)
        .await
        .unwrap();
    assert_eq!(overview.commits_ahead.len(), MAX_GIT_COMMITS);
    assert_eq!(overview.commits_ahead_total, MAX_GIT_COMMITS + 5);
    assert_eq!(overview.files.len(), MAX_GIT_FILES);
    assert_eq!(overview.files_total, MAX_GIT_FILES + 5);
}
