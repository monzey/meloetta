use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn launch(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_meloetta"))
        .current_dir(directory)
        .args(arguments)
        .output()
        .unwrap()
}

fn startup_failure(directory: &Path, arguments: &[&str]) -> String {
    let result = launch(directory, arguments);
    assert!(!result.status.success(), "{arguments:?}");
    let error: serde_json::Value = serde_json::from_slice(&result.stderr).unwrap();
    assert_eq!(error["fields"]["event"], "startup_failed");
    error["fields"]["reason"].as_str().unwrap().to_owned()
}

#[test]
fn selects_the_workflow_by_default_or_by_either_explicit_form() {
    let directory = tempfile::tempdir().unwrap();
    let directory = directory.path();
    let relative_path = "alternate config/WORKFLOW.md";
    let explicit_path = directory.join(relative_path);
    fs::create_dir(explicit_path.parent().unwrap()).unwrap();

    // Distinct parse errors identify the selected file before startup reaches the dashboard.
    fs::write(directory.join("WORKFLOW.md"), "").unwrap();
    fs::write(&explicit_path, "---\n").unwrap();

    for arguments in [&[][..], &["--port", "0"][..]] {
        assert_eq!(
            startup_failure(directory, arguments),
            "workflow must start with YAML front matter"
        );
    }

    for path in [relative_path, explicit_path.to_str().unwrap()] {
        for arguments in [
            vec![path],
            vec!["--workflow", path],
            vec![path, "--port", "0"],
            vec!["--port", "0", path],
            vec!["--workflow", path, "--port", "0"],
            vec!["--port", "0", "--workflow", path],
        ] {
            assert_eq!(
                startup_failure(directory, &arguments),
                "unterminated workflow front matter",
                "{arguments:?}"
            );
        }
    }
}

#[test]
fn rejects_conflicting_workflow_arguments() {
    let directory = tempfile::tempdir().unwrap();
    for arguments in [
        &["first.md", "second.md"][..],
        &["--workflow", "first.md", "--workflow", "second.md"][..],
    ] {
        assert_eq!(
            startup_failure(directory.path(), arguments),
            "multiple workflow paths provided"
        );
    }
    for arguments in [
        ["first.md", "--workflow", "second.md"],
        ["--workflow", "first.md", "second.md"],
    ] {
        assert_eq!(
            startup_failure(directory.path(), &arguments),
            "cannot combine a positional workflow path with --workflow"
        );
    }
}

#[test]
fn missing_workflow_error_names_the_requested_file() {
    let directory = tempfile::tempdir().unwrap();
    for (arguments, path) in [
        (&[][..], "WORKFLOW.md"),
        (&["missing/WORKFLOW.md"][..], "missing/WORKFLOW.md"),
        (
            &["--workflow", "missing/WORKFLOW.md"][..],
            "missing/WORKFLOW.md",
        ),
    ] {
        let error = fs::read_to_string(directory.path().join(path)).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        assert_eq!(
            startup_failure(directory.path(), arguments),
            format!("cannot read workflow '{path}': {error}")
        );
    }
}

#[test]
fn help_describes_both_workflow_forms_and_the_default() {
    let directory = tempfile::tempdir().unwrap();
    for flag in ["--help", "-h"] {
        let result = launch(directory.path(), &[flag]);
        assert!(result.status.success());
        let help = String::from_utf8(result.stdout).unwrap();
        assert!(help.contains("[<workflow-path> | --workflow <path>]"));
        assert!(help.contains("[--port <0..65535>]"));
        assert!(help.contains("./WORKFLOW.md"));
    }
}
