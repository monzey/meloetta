use std::process::Command;
use yaml_serde::Value;

fn workflow() -> Value {
    yaml_serde::from_str(include_str!("../.github/workflows/release.yml")).unwrap()
}

fn step<'a>(job: &'a Value, name: &str) -> &'a Value {
    job["steps"]
        .as_sequence()
        .expect("job steps")
        .iter()
        .find(|step| step["name"].as_str() == Some(name))
        .unwrap_or_else(|| panic!("missing step: {name}"))
}

#[test]
fn release_builds_both_static_targets_on_native_runners() {
    let workflow = workflow();
    let build = &workflow["jobs"]["build"];
    let matrix = build["strategy"]["matrix"]["include"]
        .as_sequence()
        .expect("native release matrix");
    assert_eq!(matrix.len(), 2);

    for (arch, runner, target) in [
        ("x86_64", "ubuntu-24.04", "x86_64-unknown-linux-musl"),
        ("aarch64", "ubuntu-24.04-arm", "aarch64-unknown-linux-musl"),
    ] {
        let entry = matrix
            .iter()
            .find(|entry| entry["arch"].as_str() == Some(arch))
            .unwrap_or_else(|| panic!("missing target for {arch}"));
        assert_eq!(entry["runner"].as_str(), Some(runner));
        assert_eq!(entry["target"].as_str(), Some(target));
    }

    assert_eq!(build["runs-on"].as_str(), Some("${{ matrix.runner }}"));
    assert_eq!(
        build["env"]["RUST_TARGET"].as_str(),
        Some("${{ matrix.target }}")
    );
}

#[test]
fn both_triggers_select_a_version_tag() {
    let workflow = workflow();
    let triggers = &workflow["on"];
    assert_eq!(
        triggers["push"]["tags"][0].as_str(),
        Some("v[0-9]+.[0-9]+.[0-9]+")
    );
    assert_eq!(
        triggers["workflow_dispatch"]["inputs"]["tag"]["required"].as_bool(),
        Some(true)
    );
    assert_eq!(
        workflow["env"]["RELEASE_TAG"].as_str(),
        Some("${{ inputs.tag || github.ref_name }}")
    );

    let build = &workflow["jobs"]["build"];
    let checkout = step(build, "Checkout");
    assert_eq!(
        checkout["with"]["ref"].as_str(),
        Some("${{ format('refs/tags/{0}', inputs.tag || github.ref_name) }}")
    );

    let script = step(build, "Validate release tag")["run"].as_str().unwrap();
    for (tag, valid) in [("v1.2.3", true), ("main", false), ("v1.2.3-rc1", false)] {
        let output = Command::new("bash")
            .args(["-e", "-c", script])
            .env("RELEASE_TAG", tag)
            .output()
            .expect("run tag validation");
        assert_eq!(output.status.success(), valid, "{tag}");
    }
}

#[test]
fn dashboard_is_tested_and_built_before_the_locked_cargo_tests() {
    let workflow = workflow();
    let steps = workflow["jobs"]["build"]["steps"]
        .as_sequence()
        .expect("build steps");
    let dashboard = steps
        .iter()
        .position(|step| {
            let run = step["run"].as_str().unwrap_or("");
            let install = run.find("npm --prefix dashboard ci");
            let test = run.find("npm --prefix dashboard test");
            let build = run.find("npm --prefix dashboard run build");
            matches!((install, test, build), (Some(install), Some(test), Some(build)) if install < test && test < build)
        })
        .expect("dashboard install, test, and build");
    let cargo = steps
        .iter()
        .position(|step| {
            step["run"]
                .as_str()
                .is_some_and(|run| run.contains("cargo +stable test --locked"))
        })
        .expect("locked cargo tests");
    assert!(dashboard < cargo);
}

#[test]
fn publication_waits_for_the_matrix_and_passes_four_assets_to_one_release() {
    let workflow = workflow();
    let publish = &workflow["jobs"]["publish"];
    assert_eq!(publish["needs"].as_str(), Some("build"));
    let script = step(publish, "Publish assets")["run"].as_str().unwrap();

    let output = Command::new("bash")
        .args([
            "-e",
            "-c",
            &format!("PATH=''\ngh() {{ printf '%s\\n' \"$@\"; }}\n{script}"),
        ])
        .env("RELEASE_TAG", "v1.2.3")
        .env("GITHUB_REPOSITORY", "example/meloetta")
        .output()
        .expect("run publication step with a local gh stub");
    assert!(output.status.success(), "{:?}", output);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout.lines().collect::<Vec<_>>(),
        [
            "release",
            "create",
            "v1.2.3",
            "dist/meloetta-v1.2.3-linux-x86_64-musl.tar.gz",
            "dist/meloetta-v1.2.3-linux-x86_64-musl.tar.gz.sha256",
            "dist/meloetta-v1.2.3-linux-aarch64-musl.tar.gz",
            "dist/meloetta-v1.2.3-linux-aarch64-musl.tar.gz.sha256",
            "--repo",
            "example/meloetta",
            "--verify-tag",
            "--generate-notes",
        ]
    );
}
