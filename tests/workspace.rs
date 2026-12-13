use meloetta::{
    tracker::Ticket,
    workflow::HooksSettings,
    workspace::{MAX_GIT_COMMITS, MAX_GIT_FILES, Workspaces, is_hook_error, key},
};
use serde_json::Value;
use std::{
    ffi::OsStr,
    fs,
    io::{self, Write},
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::Command,
    sync::{Arc, Mutex, OnceLock},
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
    assert!(workspaces.cleanup(&ticket).await.is_err());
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
    assert!(
        workspaces
            .git_overview(&ticket.id, &ticket.identifier)
            .await
            .is_none()
    );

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
    let hook = copy.join(".git/hooks/fsmonitor-watchman");
    let hook_marker = hook.with_file_name("hook-ran");
    symlink(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/mark_hook_run.sh"
        ),
        &hook,
    )
    .unwrap();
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
    assert_eq!(
        overview.commits_ahead[0].subject,
        "fix: second local commit"
    );
    assert_eq!(
        overview.commits_ahead[1].subject,
        "feat: first local commit"
    );
    assert!(overview.dirty);
    assert_eq!(overview.files_total, 4);
    for file in &overview.files {
        assert!(
            !file.path.starts_with('/'),
            "must be relative: {}",
            file.path
        );
        assert!(
            !file.path.contains(".."),
            "must stay in copy: {}",
            file.path
        );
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
    assert!(
        workspaces
            .git_overview("other-id", &ticket.identifier)
            .await
            .is_none()
    );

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
    workspaces.cleanup(&ticket).await.unwrap();
    assert!(
        workspaces
            .git_overview(&ticket.id, &ticket.identifier)
            .await
            .is_none()
    );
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

#[derive(Clone, Default)]
struct LogCapture(Arc<Mutex<Vec<u8>>>);

impl LogCapture {
    fn events(&self, issue_id: &str) -> Vec<Value> {
        let raw = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
        raw.lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|entry| entry["fields"]["issue_id"] == issue_id)
            .collect()
    }
}

impl Write for LogCapture {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn capture_logs() -> &'static LogCapture {
    static CAPTURE: OnceLock<LogCapture> = OnceLock::new();
    CAPTURE.get_or_init(|| {
        let capture = LogCapture::default();
        let writer = capture.clone();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::set_global_default(subscriber).unwrap();
        capture
    })
}

fn pid_alive(pid: i32) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
}

#[tokio::test]
async fn after_create_runs_once_in_workspace_and_scrubs_configured_secrets() {
    let capture = capture_logs();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    init_source(&source);
    let root = dir.path().join("copies");
    let log_file = dir.path().join("after-create.log");
    let hooks = HooksSettings {
        after_create: Some(format!(
            "printf '%s|%s|%s\\n' \"$PWD\" \"${{CARGO_PKG_NAME:-unset}}\" \"${{MELOETTA_GITHUB_PUBLISH_TOKEN:-unset}}\" >> '{}'\n",
            log_file.display()
        )),
        ..HooksSettings::default()
    };
    let workspaces = Workspaces::new(&root, &source)
        .unwrap()
        .with_hooks(hooks)
        .with_removed_env("CARGO_PKG_NAME");
    let ticket = Ticket {
        id: "hook-create-once".into(),
        identifier: "GH-601".into(),
        ..Ticket::default()
    };
    let (_tx, mut stop) = watch::channel(false);

    let first = workspaces.prepare(&ticket, &mut stop).await.unwrap();
    let second = workspaces.prepare(&ticket, &mut stop).await.unwrap();
    assert_eq!(first, second);

    let lines: Vec<_> = fs::read_to_string(&log_file)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(lines, vec![format!("{}|unset|unset", first.display())]);

    let events = capture.events(&ticket.id);
    assert!(events.iter().any(|entry| {
        entry["fields"]["event"] == "hook_started" && entry["fields"]["hook"] == "after_create"
    }));
    assert!(events.iter().any(|entry| {
        entry["fields"]["event"] == "hook_completed" && entry["fields"]["hook"] == "after_create"
    }));
}

#[tokio::test]
async fn after_create_failure_timeout_and_cancellation_leave_no_copy_and_truncate_logs() {
    let capture = capture_logs();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    init_source(&source);
    let root = dir.path().join("copies");
    let (_tx, mut stop) = watch::channel(false);

    // 1. Failure with large output (> 2000 chars) removes partial copy and truncates output
    let failing = Workspaces::new(&root, &source)
        .unwrap()
        .with_hooks(HooksSettings {
            after_create: Some("printf '%0.sX' {1..2500}; echo >&2; exit 7".into()),
            timeout_ms: 5_000,
            ..HooksSettings::default()
        });
    let failed_ticket = Ticket {
        id: "hook-create-fail".into(),
        identifier: "GH-602".into(),
        ..Ticket::default()
    };
    let error = failing
        .prepare(&failed_ticket, &mut stop)
        .await
        .unwrap_err();
    assert!(is_hook_error(&error));
    assert!(!failing.path(&failed_ticket).exists());
    let fail_log = capture
        .events(&failed_ticket.id)
        .into_iter()
        .find(|entry| entry["fields"]["event"] == "hook_failed")
        .expect("hook_failed log");
    assert_eq!(fail_log["fields"]["hook"], "after_create");
    assert_eq!(fail_log["fields"]["exit_code"], 7);
    let output = fail_log["fields"]["output"]
        .as_str()
        .expect("truncated output");
    assert!(output.ends_with("..."));
    assert!(output.chars().count() <= 512);

    // 2. Timeout terminates child process group and removes partial copy
    let pid_file = dir.path().join("after-create-sleep.pid");
    let timing_out = Workspaces::new(&root, &source)
        .unwrap()
        .with_hooks(HooksSettings {
            after_create: Some(format!(
                "sleep 30 &\necho $! > '{}'\nwait\n",
                pid_file.display()
            )),
            timeout_ms: 400,
            ..HooksSettings::default()
        });
    let timeout_ticket = Ticket {
        id: "hook-create-timeout".into(),
        identifier: "GH-603".into(),
        ..Ticket::default()
    };
    let error = timing_out
        .prepare(&timeout_ticket, &mut stop)
        .await
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert!(is_hook_error(&error));
    assert!(!timing_out.path(&timeout_ticket).exists());
    let sleep_pid: i32 = fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(
        !pid_alive(sleep_pid),
        "child sleep process should be terminated"
    );
    assert!(capture.events(&timeout_ticket.id).iter().any(|entry| {
        entry["fields"]["event"] == "hook_timed_out" && entry["fields"]["hook"] == "after_create"
    }));

    // 3. Cancellation interrupts after_create and removes partial copy
    let started_marker = dir.path().join("after-create-started");
    let cancelling = Workspaces::new(&root, &source)
        .unwrap()
        .with_hooks(HooksSettings {
            after_create: Some(format!("touch '{}'\nsleep 30\n", started_marker.display())),
            timeout_ms: 5_000,
            ..HooksSettings::default()
        });
    let cancel_ticket = Ticket {
        id: "hook-create-cancel".into(),
        identifier: "GH-604".into(),
        ..Ticket::default()
    };
    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    let marker = started_marker.clone();
    let trigger = tokio::spawn(async move {
        while !marker.exists() {
            time::sleep(Duration::from_millis(10)).await;
        }
        let _ = cancel_tx.send(true);
    });
    let error = cancelling
        .prepare(&cancel_ticket, &mut cancel_rx)
        .await
        .unwrap_err();
    trigger.await.unwrap();
    assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    assert!(!cancelling.path(&cancel_ticket).exists());
    assert!(capture.events(&cancel_ticket.id).iter().any(|entry| {
        entry["fields"]["event"] == "hook_cancelled" && entry["fields"]["hook"] == "after_create"
    }));
}

#[tokio::test]
async fn before_run_executes_in_workspace_and_fails_on_error_timeout_or_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    init_source(&source);
    let root = dir.path().join("copies");
    let (_tx, mut stop) = watch::channel(false);
    let ticket = Ticket {
        id: "hook-before-run".into(),
        identifier: "GH-605".into(),
        ..Ticket::default()
    };
    let base = Workspaces::new(&root, &source).unwrap();
    let copy = base.prepare(&ticket, &mut stop).await.unwrap();

    // Success runs in workspace cwd
    let cwd_file = dir.path().join("before-run.cwd");
    let ok_ws = base.clone().with_hooks(HooksSettings {
        before_run: Some(format!("printf '%s' \"$PWD\" > '{}'\n", cwd_file.display())),
        ..HooksSettings::default()
    });
    ok_ws
        .run_before_run(&ticket, &copy, &mut stop)
        .await
        .unwrap();
    assert_eq!(
        fs::read_to_string(&cwd_file).unwrap(),
        copy.display().to_string()
    );

    // Wrong owner refused without executing hook
    let foreign_marker = dir.path().join("foreign-before-run");
    let foreign_ticket = Ticket {
        id: "other-owner".into(),
        ..ticket.clone()
    };
    let foreign_ws = base.clone().with_hooks(HooksSettings {
        before_run: Some(format!("touch '{}'\n", foreign_marker.display())),
        ..HooksSettings::default()
    });
    assert!(
        foreign_ws
            .run_before_run(&foreign_ticket, &copy, &mut stop)
            .await
            .is_err()
    );
    assert!(!foreign_marker.exists());

    // Non-zero exit fails
    let fail_ws = base.clone().with_hooks(HooksSettings {
        before_run: Some("echo 'bad setup' >&2; exit 3".into()),
        ..HooksSettings::default()
    });
    let error = fail_ws
        .run_before_run(&ticket, &copy, &mut stop)
        .await
        .unwrap_err();
    assert!(is_hook_error(&error));

    // Timeout fails with TimedOut and stops descendants
    let pid_file = dir.path().join("before-run-sleep.pid");
    let timeout_ws = base.clone().with_hooks(HooksSettings {
        before_run: Some(format!(
            "sleep 30 &\necho $! > '{}'\nwait\n",
            pid_file.display()
        )),
        timeout_ms: 400,
        ..HooksSettings::default()
    });
    let error = timeout_ws
        .run_before_run(&ticket, &copy, &mut stop)
        .await
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    let sleep_pid: i32 = fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(!pid_alive(sleep_pid));

    // Cancellation stops before_run
    let started_marker = dir.path().join("before-run-started");
    let cancel_ws = base.with_hooks(HooksSettings {
        before_run: Some(format!("touch '{}'\nsleep 30\n", started_marker.display())),
        timeout_ms: 5_000,
        ..HooksSettings::default()
    });
    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    let marker = started_marker.clone();
    let trigger = tokio::spawn(async move {
        while !marker.exists() {
            time::sleep(Duration::from_millis(10)).await;
        }
        let _ = cancel_tx.send(true);
    });
    let error = cancel_ws
        .run_before_run(&ticket, &copy, &mut cancel_rx)
        .await
        .unwrap_err();
    trigger.await.unwrap();
    assert_eq!(error.kind(), io::ErrorKind::Interrupted);
}

#[tokio::test]
async fn after_run_and_before_remove_log_errors_and_preserve_safety_and_cleanup() {
    let capture = capture_logs();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    init_source(&source);
    let root = dir.path().join("copies");
    let (_tx, mut stop) = watch::channel(false);
    let ticket = Ticket {
        id: "hook-nonblocking".into(),
        identifier: "GH-606".into(),
        ..Ticket::default()
    };
    let base = Workspaces::new(&root, &source).unwrap();

    // before_remove does NOT run when workspace is absent
    let absent_marker = dir.path().join("absent-before-remove");
    base.clone()
        .with_hooks(HooksSettings {
            before_remove: Some(format!("touch '{}'\n", absent_marker.display())),
            ..HooksSettings::default()
        })
        .cleanup(&ticket)
        .await
        .unwrap();
    assert!(!absent_marker.exists());

    // Prepare workspace and test after_run failure & timeout (logged, not fatal)
    let copy = base.prepare(&ticket, &mut stop).await.unwrap();
    let after_cwd = dir.path().join("after-run.cwd");
    base.clone()
        .with_hooks(HooksSettings {
            after_run: Some(format!(
                "printf '%s' \"$PWD\" > '{}'\necho after-boom >&2\nexit 9\n",
                after_cwd.display()
            )),
            ..HooksSettings::default()
        })
        .run_after_run(&ticket, &copy)
        .await;
    assert_eq!(
        fs::read_to_string(&after_cwd).unwrap(),
        copy.display().to_string()
    );
    base.clone()
        .with_hooks(HooksSettings {
            after_run: Some("sleep 30".into()),
            timeout_ms: 150,
            ..HooksSettings::default()
        })
        .run_after_run(&ticket, &copy)
        .await;
    let events = capture.events(&ticket.id);
    assert!(events.iter().any(|entry| {
        entry["fields"]["event"] == "hook_failed" && entry["fields"]["hook"] == "after_run"
    }));
    assert!(events.iter().any(|entry| {
        entry["fields"]["event"] == "hook_timed_out" && entry["fields"]["hook"] == "after_run"
    }));

    // Wrong owner does NOT run before_remove and refuses deletion
    let foreign_ticket = Ticket {
        id: "wrong-owner".into(),
        ..ticket.clone()
    };
    let foreign_remove_marker = dir.path().join("foreign-remove");
    assert!(
        base.clone()
            .with_hooks(HooksSettings {
                before_remove: Some(format!("touch '{}'\n", foreign_remove_marker.display())),
                ..HooksSettings::default()
            })
            .cleanup(&foreign_ticket)
            .await
            .is_err()
    );
    assert!(!foreign_remove_marker.exists());
    assert!(copy.exists());

    // before_remove failure still deletes workspace
    let remove_cwd = dir.path().join("before-remove-fail.cwd");
    base.clone()
        .with_hooks(HooksSettings {
            before_remove: Some(format!(
                "printf '%s' \"$PWD\" > '{}'\nexit 5\n",
                remove_cwd.display()
            )),
            ..HooksSettings::default()
        })
        .cleanup(&ticket)
        .await
        .unwrap();
    assert_eq!(
        fs::read_to_string(&remove_cwd).unwrap(),
        copy.display().to_string()
    );
    assert!(!copy.exists());

    // before_remove timeout still deletes workspace and kills descendants
    let copy2 = base.prepare(&ticket, &mut stop).await.unwrap();
    let pid_file = dir.path().join("before-remove-sleep.pid");
    base.with_hooks(HooksSettings {
        before_remove: Some(format!(
            "sleep 30 &\necho $! > '{}'\nwait\n",
            pid_file.display()
        )),
        timeout_ms: 400,
        ..HooksSettings::default()
    })
    .cleanup(&ticket)
    .await
    .unwrap();
    assert!(!copy2.exists());
    let sleep_pid: i32 = fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(!pid_alive(sleep_pid));
    let events = capture.events(&ticket.id);
    assert!(events.iter().any(|entry| {
        entry["fields"]["event"] == "hook_failed" && entry["fields"]["hook"] == "before_remove"
    }));
    assert!(events.iter().any(|entry| {
        entry["fields"]["event"] == "hook_timed_out" && entry["fields"]["hook"] == "before_remove"
    }));
}

#[tokio::test]
async fn clear_local_handoff_verifies_ownership_and_rejects_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    init_source(&source);
    let root = dir.path().join("copies");
    let workspaces = Workspaces::new(&root, &source).unwrap();
    let (_tx, mut stop) = watch::channel(false);
    let ticket = Ticket {
        id: "ticket-69".into(),
        identifier: "GH-69".into(),
        ..Ticket::default()
    };

    // Absent workspace / marker returns Ok(false)
    assert!(!workspaces.clear_local_handoff(&ticket).unwrap());

    // Prepared workspace without marker returns Ok(false)
    let copy = workspaces.prepare(&ticket, &mut stop).await.unwrap();
    assert!(!workspaces.clear_local_handoff(&ticket).unwrap());

    // Regular marker file owned by ticket is removed and returns Ok(true)
    let marker = copy.join(".git/meloetta-local-handoff");
    fs::write(&marker, "").unwrap();
    assert!(workspaces.clear_local_handoff(&ticket).unwrap());
    assert!(!marker.exists());

    // Wrong owner rejects removal and preserves marker
    let other_ticket = Ticket {
        id: "other-id".into(),
        identifier: "GH-69".into(),
        ..Ticket::default()
    };
    fs::write(&marker, "").unwrap();
    assert!(workspaces.clear_local_handoff(&other_ticket).is_err());
    assert!(marker.exists());
    fs::remove_file(&marker).unwrap();

    // Symlink marker is rejected and target is untouched
    let target = dir.path().join("outside-file");
    fs::write(&target, "keep").unwrap();
    std::os::unix::fs::symlink(&target, &marker).unwrap();
    assert!(workspaces.clear_local_handoff(&ticket).is_err());
    assert!(target.exists());
    assert_eq!(fs::read_to_string(&target).unwrap(), "keep");
}

#[tokio::test]
async fn workspace_hooks_exclude_declared_notification_env_vars() {
    const TEST: &str = "workspace_hooks_exclude_declared_notification_env_vars";
    if std::env::var_os("MELOETTA_HOOK_NTFY_TEST_CHILD").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env("MELOETTA_HOOK_NTFY_TEST_CHILD", "1")
            .env("MELOETTA_NTFY_URL", "https://ntfy.example/secret-topic")
            .env("MELOETTA_NTFY_TOKEN", "tk_secret_hook_token")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }

    let workflow = meloetta::workflow::Workflow::parse(
        "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $TRACKER_TOKEN\n  required_labels: [meloetta]\nworkspace:\n  root: /tmp/copies\n  source: /tmp/source\nnotifications:\n  ntfy:\n    url: $MELOETTA_NTFY_URL\n    token: $MELOETTA_NTFY_TOKEN\n---\n",
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    init_source(&source);
    let root = dir.path().join("copies");
    let dump = dir.path().join("hook-env.txt");
    let script = format!(
        "printf '%s|%s\\n' \"${{MELOETTA_NTFY_URL-}}\" \"${{MELOETTA_NTFY_TOKEN-}}\" >> '{}'\n",
        dump.display()
    );
    let workspaces = Workspaces::new(&root, &source)
        .unwrap()
        .with_hooks(HooksSettings {
            after_create: Some(script.clone()),
            before_run: Some(script.clone()),
            after_run: Some(script.clone()),
            before_remove: Some(script),
            ..HooksSettings::default()
        })
        .with_removed_envs(workflow.settings.notification_secret_envs());
    let (_tx, mut stop) = watch::channel(false);
    let ticket = Ticket {
        id: "ticket-ntfy-hook".into(),
        identifier: "GH-50".into(),
        ..Ticket::default()
    };
    let copy = workspaces.prepare(&ticket, &mut stop).await.unwrap();
    workspaces
        .run_before_run(&ticket, &copy, &mut stop)
        .await
        .unwrap();
    workspaces.run_after_run(&ticket, &copy).await;
    workspaces.cleanup(&ticket).await.unwrap();
    assert_eq!(fs::read_to_string(&dump).unwrap(), "|\n|\n|\n|\n");
}
