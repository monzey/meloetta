use yaml_serde::Value;

const LOCAL_CARGO: &str = r#"cargo test --locked --lib --bins \
  --test antigravity_contract --test build_version --test claude_contract \
  --test cli --test ci_contract --test codex_contract --test grok_contract \
  --test multi_workflow --test ntfy_contract --test orchestration \
  --test release_contract --test speckit --test workflow --test workspace"#;

fn workflow(path: &str) -> Value {
    yaml_serde::from_str(path).unwrap()
}

fn runs<'a>(workflow: &'a Value, job: &str) -> Vec<&'a str> {
    workflow["jobs"][job]["steps"]
        .as_sequence()
        .unwrap_or_else(|| panic!("missing job {job}"))
        .iter()
        .filter_map(|step| step["run"].as_str())
        .collect()
}

fn contains_in_order(script: &str, parts: &[&str]) -> bool {
    let mut rest = script;
    for part in parts {
        let Some(index) = rest.find(part) else {
            return false;
        };
        rest = &rest[index + part.len()..];
    }
    true
}

fn bracket_array(value: &str) -> &str {
    let value = value.trim_start();
    assert!(value.starts_with('['), "ignore value starts with an array");
    let mut depth = 0;
    for (index, character) in value.char_indices() {
        match character {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return &value[..=index];
                }
            }
            _ => {}
        }
    }
    panic!("unclosed ignore array");
}

fn quoted_value<'a>(table: &'a str, key: &str) -> Option<&'a str> {
    let marker = format!("{key} =");
    let start = table.find(&marker)? + marker.len();
    let rest = table[start..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn ignore_entries_are_justified(array: &str) -> bool {
    let array = array.trim();
    if array == "[]" {
        return true;
    }
    let Some(inner) = array
        .strip_prefix('[')
        .and_then(|body| body.strip_suffix(']'))
    else {
        return false;
    };
    let mut rest = inner;
    let mut saw_entry = false;
    while let Some(start) = rest.find('{') {
        if rest[..start].contains('"') {
            return false;
        }
        let Some(end) = rest[start..].find('}') else {
            return false;
        };
        let table = &rest[start + 1..start + end];
        let justified = quoted_value(table, "id").is_some_and(|id| !id.trim().is_empty())
            && quoted_value(table, "reason").is_some_and(|reason| !reason.trim().is_empty());
        if !justified {
            return false;
        }
        saw_entry = true;
        rest = &rest[start + end + 1..];
    }
    saw_entry && !rest.contains('"')
}

#[test]
fn verification_workflow_fails_on_format_lint_and_unjustified_audits() {
    let workflow = workflow(include_str!("../.github/workflows/nix.yml"));
    let lint = runs(&workflow, "lint");
    for command in [
        "cargo +stable fmt --check",
        "cargo +stable clippy --all-targets --locked -- -D warnings",
        "npm --prefix dashboard run lint",
        "cargo deny check advisories",
        "npm --prefix dashboard run audit",
    ] {
        assert!(
            lint.iter().any(|run| run.contains(command)),
            "missing lint command: {command}"
        );
    }

    let test = runs(&workflow, "test").join("\n");
    assert!(contains_in_order(
        &test,
        &[
            "npm --prefix dashboard ci",
            "npm --prefix dashboard test",
            "npm --prefix dashboard run build",
            "cargo +stable test --locked",
        ]
    ));

    let e2e = runs(&workflow, "e2e").join("\n");
    assert!(contains_in_order(
        &e2e,
        &[
            "npm --prefix dashboard run build",
            "cargo +stable build --locked",
            "npm --prefix dashboard/e2e test",
        ]
    ));
}

#[test]
fn audit_exceptions_require_a_non_empty_reason() {
    assert!(ignore_entries_are_justified("[]"));
    assert!(ignore_entries_are_justified(
        "[{ id = \"RUSTSEC-2024-0001\", reason = \"pas d'impact sur ce binaire\" }]"
    ));
    assert!(!ignore_entries_are_justified("[\"RUSTSEC-2024-0001\"]"));
    assert!(!ignore_entries_are_justified(
        "[{ id = \"RUSTSEC-2024-0001\", reason = \"\" }]"
    ));
    assert!(!ignore_entries_are_justified(
        "[{ id = \"\", reason = \"motif\" }]"
    ));

    let deny = include_str!("../deny.toml");
    let ignore = deny
        .find("ignore")
        .and_then(|index| {
            deny[index..]
                .find('=')
                .map(|offset| &deny[index + offset + 1..])
        })
        .map(bracket_array)
        .expect("deny.toml advisories.ignore");
    assert!(ignore_entries_are_justified(ignore), "{ignore}");

    let exceptions: serde_json::Value =
        serde_json::from_str(include_str!("../dashboard/audit-exceptions.json")).unwrap();
    let exceptions = exceptions.as_array().expect("exception array");
    for exception in exceptions {
        assert!(
            exception["id"]
                .as_str()
                .is_some_and(|id| !id.trim().is_empty())
        );
        assert!(
            exception["reason"]
                .as_str()
                .is_some_and(|reason| !reason.trim().is_empty())
        );
    }
}

#[test]
fn nix_checks_run_the_rust_package_and_the_dashboard_tests() {
    let package = include_str!("../package.nix");
    let pre_check = package
        .split_once("preCheck = ''")
        .and_then(|(_, rest)| rest.split_once("''"))
        .map(|(body, _)| body)
        .expect("preCheck");
    assert!(pre_check.contains("npm --prefix dashboard test"));
    let pre_build = package
        .split_once("preBuild = ''")
        .and_then(|(_, rest)| rest.split_once("''"))
        .map(|(body, _)| body)
        .expect("preBuild");
    assert!(pre_build.contains("npm --prefix dashboard run build"));

    let flake = include_str!("../flake.nix");
    assert!(flake.contains("x86_64-linux"));
    assert!(flake.contains("aarch64-linux"));
    assert!(flake.contains("meloetta = self.packages.${system}.default"));
    assert!(flake.contains("checks"));
}

#[test]
fn workflow_documents_every_socket_free_target_and_the_socket_targets() {
    let workflow = include_str!("../WORKFLOW.md");
    let section = workflow
        .split_once("## Vérifications")
        .and_then(|(_, rest)| rest.split_once("## Cycle Spec Kit"))
        .map(|(section, _)| section)
        .expect("verification section");
    assert!(section.contains(LOCAL_CARGO));
    assert!(section.contains("`github_contract`"));
    assert!(section.contains("`ntfy_http_contract`"));
    assert!(section.contains("tests/github_contract/project.rs"));
    assert!(section.contains("src/adapters/github/project.rs"));
    assert!(section.contains("n’ouvrent pas de socket"));
    assert!(!section.contains("--test github_contract"));
    assert!(!section.contains("--test ntfy_http_contract"));

    let mut targets = std::fs::read_dir("tests")
        .expect("tests directory")
        .map(|entry| entry.expect("test entry").file_name())
        .filter_map(|name| {
            let name = name.to_str()?;
            name.strip_suffix(".rs").map(str::to_owned)
        })
        .filter(|name| name != "github_contract" && name != "ntfy_http_contract")
        .collect::<Vec<_>>();
    targets.sort();
    for target in targets {
        assert!(
            section.contains(&format!("--test {target}")),
            "missing socket-free target {target}"
        );
    }
}
