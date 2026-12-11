use meloetta::{tracker::Ticket, workflow::Workflow};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
};

const LEGACY: &str = "specs/021-recover-pr-conflicts";
const OTHER_LEGACY: &str = "specs/021-concurrent-agent-sessions";
const FEATURE_STATE: &str = ".specify/feature.json";

fn checked(output: Output) -> Output {
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn git(path: &Path, args: &[&str]) {
    checked(
        Command::new("git")
            .current_dir(path)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args(args)
            .output()
            .unwrap(),
    );
}

fn script(path: &Path, name: &str) -> Command {
    let mut command = Command::new("bash");
    command
        .arg(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(".specify/scripts/bash")
                .join(name),
        )
        .current_dir(path)
        .env_remove("SPECIFY_INIT_DIR")
        .env_remove("SPECIFY_FEATURE")
        .env_remove("SPECIFY_FEATURE_DIRECTORY")
        .env_remove("SPECIFY_FEATURE_NO_PERSIST");
    command
}

fn json(command: &mut Command) -> Value {
    let output = checked(command.arg("--json").output().unwrap());
    serde_json::from_slice(&output.stdout).unwrap()
}

fn rejected(command: &mut Command, message: &str) {
    let output = command.output().unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(message), "{stderr}");
}

fn prepare_main(source: &Path) {
    let upstream_templates = Path::new(env!("CARGO_MANIFEST_DIR")).join(".specify/templates");
    let templates = source.join(".specify/templates");
    fs::create_dir_all(templates.join("overrides")).unwrap();
    for template in ["spec-template.md", "plan-template.md", "tasks-template.md"] {
        fs::copy(upstream_templates.join(template), templates.join(template)).unwrap();
    }
    fs::write(
        templates.join("overrides/spec-template.md"),
        "# Test template\n",
    )
    .unwrap();
    for legacy in [LEGACY, OTHER_LEGACY] {
        fs::create_dir_all(source.join(legacy)).unwrap();
        for document in ["spec.md", "plan.md", "tasks.md"] {
            fs::write(source.join(legacy).join(document), legacy).unwrap();
        }
    }
    git(source, &["init", "-qb", "main"]);
    git(source, &["add", "."]);
    git(
        source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-qm",
            "main",
        ],
    );
}

fn clone_main(source: &Path, name: &str) -> PathBuf {
    git(source, &["clone", "-q", ".", name]);
    source.join(name)
}

fn specify(path: &Path, issue: &str, slug: &str) -> Value {
    json(script(path, "create-new-feature.sh").args(["--issue", issue, "--short-name", slug, slug]))
}

fn check_feature(path: &Path, feature: &Path) {
    let result = json(script(path, "check-prerequisites.sh").args([
        "--require-spec",
        "--require-tasks",
        "--include-tasks",
    ]));
    assert_eq!(result["FEATURE_DIR"], feature.to_str().unwrap());
    assert_eq!(result["AVAILABLE_DOCS"], serde_json::json!(["tasks.md"]));
    let tasks = json(&mut script(path, "setup-tasks.sh"));
    assert_eq!(tasks["FEATURE_DIR"], feature.to_str().unwrap());
}

#[test]
fn repository_workflow_passes_the_issue_identifier_to_specify() {
    let workflow = Workflow::parse(include_str!("../WORKFLOW.md")).unwrap();
    let ticket = Ticket {
        identifier: "GH-49".into(),
        description: Some("Change the fixture".into()),
        ..Ticket::default()
    };
    let prompt = workflow.render(&ticket, None).unwrap();
    assert!(prompt.contains("create-new-feature.sh --json --issue GH-49"));
}

#[test]
fn parallel_tickets_use_distinct_prefixes_from_the_same_main() {
    let fixture = tempfile::tempdir().unwrap();
    prepare_main(fixture.path());
    let first = clone_main(fixture.path(), "GH-49");
    let second = clone_main(fixture.path(), "GH-50");
    git(&first, &["switch", "-qc", "meloetta/GH-49"]);
    git(&second, &["switch", "-q", "--detach"]);

    let (a, b) = thread::scope(|scope| {
        let a = scope.spawn(|| specify(&first, "GH-49", "same-title"));
        let b = specify(&second, "GH-50", "same-title");
        (a.join().unwrap(), b)
    });

    for (copy, issue, result) in [(&first, "GH-49", a), (&second, "GH-50", b)] {
        let feature = copy.join(format!("specs/{issue}-same-title"));
        let spec_file = feature.join("spec.md");
        assert_eq!(result["SPEC_FILE"], spec_file.to_str().unwrap());
        let template = json(script(copy, "resolve-template.sh").arg("spec-template"));
        assert_eq!(
            fs::read_to_string(spec_file).unwrap(),
            template["TEMPLATE_CONTENT"]
        );
        assert_eq!(fs::read_dir(copy.join("specs")).unwrap().count(), 3);
    }
}

#[test]
fn resume_preserves_the_directory_and_documents_on_branch_and_detached_head() {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path();
    prepare_main(path);
    git(path, &["switch", "-qc", "meloetta/GH-49"]);
    let feature = path.join("specs/GH-49-original");
    fs::create_dir(&feature).unwrap();
    let initial = specify(path, "GH-49", "changed");
    assert_eq!(
        initial["SPEC_FILE"],
        feature.join("spec.md").to_str().unwrap()
    );
    fs::write(feature.join("spec.md"), "existing spec").unwrap();
    fs::write(feature.join("tasks.md"), "existing tasks").unwrap();
    fs::remove_file(path.join(FEATURE_STATE)).unwrap();

    let plan = json(&mut script(path, "setup-plan.sh"));
    assert_eq!(plan["FEATURE_DIR"], feature.to_str().unwrap());
    fs::write(feature.join("plan.md"), "existing plan").unwrap();
    check_feature(path, &feature);

    fs::write(
        path.join(FEATURE_STATE),
        serde_json::json!({"feature_directory": LEGACY}).to_string(),
    )
    .unwrap();
    check_feature(path, &feature);
    git(path, &["switch", "-q", "--detach"]);
    let resumed = specify(path, "GH-49", "renamed");
    assert_eq!(resumed, initial);
    let plan = json(&mut script(path, "setup-plan.sh"));
    assert_eq!(plan["FEATURE_DIR"], feature.to_str().unwrap());
    check_feature(path, &feature);
    assert_eq!(
        fs::read_to_string(feature.join("spec.md")).unwrap(),
        "existing spec"
    );
    assert_eq!(
        fs::read_to_string(feature.join("plan.md")).unwrap(),
        "existing plan"
    );
    assert_eq!(fs::read_dir(path.join("specs")).unwrap().count(), 3);
}

#[test]
fn issue_mode_rejects_mismatches_and_ambiguity_without_writing() {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path();
    prepare_main(path);
    git(path, &["switch", "-qc", "meloetta/GH-49"]);
    rejected(
        script(path, "create-new-feature.sh").args(["--issue", "GH-50", "Ticket"]),
        "meloetta/GH-49",
    );
    rejected(
        script(path, "create-new-feature.sh").args(["--issue", "GH-049", "Ticket"]),
        "GH-049",
    );
    for options in [&["--number", "49"][..], &["--timestamp"][..]] {
        rejected(
            script(path, "create-new-feature.sh")
                .args(options)
                .arg("Ticket"),
            "--issue",
        );
    }
    rejected(&mut script(path, "setup-plan.sh"), "GH-49");
    let dry_run = json(script(path, "create-new-feature.sh").args(["--dry-run", "Ticket"]));
    assert_eq!(
        dry_run["SPEC_FILE"],
        path.join("specs/GH-49-ticket/spec.md").to_str().unwrap()
    );
    assert_eq!(fs::read_dir(path.join("specs")).unwrap().count(), 2);

    for template in ["spec-template.md", "overrides/spec-template.md"] {
        fs::remove_file(path.join(".specify/templates").join(template)).unwrap();
    }
    rejected(
        script(path, "create-new-feature.sh").arg("Ticket"),
        "Spec template not found",
    );
    assert!(!path.join("specs/GH-49-ticket").exists());
    assert!(!path.join(FEATURE_STATE).exists());

    for name in ["GH-49-a", "GH-49-b"] {
        fs::create_dir(path.join("specs").join(name)).unwrap();
    }
    rejected(
        script(path, "create-new-feature.sh").arg("Ticket"),
        "Multiple",
    );
    rejected(&mut script(path, "setup-plan.sh"), "Multiple");
    assert!(!path.join(FEATURE_STATE).exists());
    assert_eq!(fs::read_dir(path.join("specs")).unwrap().count(), 4);
    assert!(!path.join("specs/GH-49-a/spec.md").exists());
    assert!(!path.join("specs/GH-49-b/plan.md").exists());
}

#[test]
fn legacy_specs_are_addressable_and_standalone_numbering_still_works() {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path();
    prepare_main(path);
    git(path, &["switch", "-qc", "meloetta/GH-42"]);
    let plan = json(script(path, "setup-plan.sh").env("SPECIFY_FEATURE_DIRECTORY", LEGACY));
    assert_eq!(plan["FEATURE_DIR"], path.join(LEGACY).to_str().unwrap());
    git(path, &["switch", "-q", "--detach"]);
    check_feature(path, &path.join(LEGACY));
    assert_eq!(
        fs::read_to_string(path.join(LEGACY).join("plan.md")).unwrap(),
        LEGACY
    );
    assert_eq!(
        fs::read_to_string(path.join(OTHER_LEGACY).join("plan.md")).unwrap(),
        OTHER_LEGACY
    );

    let next = json(script(path, "create-new-feature.sh").arg("Standalone"));
    assert_eq!(
        next["SPEC_FILE"],
        path.join("specs/022-standalone/spec.md").to_str().unwrap()
    );
}
