use super::{TOKEN_ENV, authenticated_git, git};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

async fn read(dir: &Path, args: &[&str]) -> Option<String> {
    let output = git(dir)
        .args(args)
        .stdout(Stdio::piped())
        .output()
        .await
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn github_https(url: &str) -> bool {
    url.strip_prefix("https://github.com/")
        .and_then(|path| {
            crate::workflow::repository_parts(path.trim_end_matches('/').trim_end_matches(".git"))
        })
        .is_some()
}

pub(crate) async fn refresh(dir: PathBuf) {
    if !matches!(
        tokio::time::timeout(Duration::from_secs(30), update(&dir)).await,
        Ok(Ok(()))
    ) {
        tracing::warn!(event="workflow_source_refresh_failed", source=%dir.display());
    }
}

async fn update(dir: &Path) -> Result<(), ()> {
    let branch = read(dir, &["symbolic-ref", "-q", "HEAD"]).await.ok_or(())?;
    let upstream = read(
        dir,
        &[
            "for-each-ref",
            "--format=%(upstream:remotename) %(upstream:remoteref)",
            &branch,
        ],
    )
    .await
    .ok_or(())?;
    let (remote, target) = upstream.split_once(' ').unwrap_or(("origin", &branch));
    let Some(url) = read(dir, &["remote", "get-url", "--", remote]).await else {
        return Ok(());
    };
    let mut fetch = if github_https(&url)
        && let Ok(token) = std::env::var(TOKEN_ENV)
    {
        authenticated_git(dir, &token)
    } else {
        git(dir)
    };
    if !fetch
        .args([
            "fetch",
            "--no-tags",
            "--no-recurse-submodules",
            "--",
            remote,
            target,
        ])
        .status()
        .await
        .is_ok_and(|s| s.success())
    {
        return Err(());
    }
    if read(dir, &["symbolic-ref", "-q", "HEAD"]).await.as_ref() != Some(&branch) {
        return Err(());
    }
    git(dir)
        .args(["merge", "--ff-only", "FETCH_HEAD"])
        .status()
        .await
        .is_ok_and(|s| s.success())
        .then_some(())
        .ok_or(())
}

#[test]
fn restrict_source_credentials_to_github_https() {
    assert!(github_https("https://github.com/org/repo.git"));
    assert!(!github_https("https://github.com.example/org/repo"));
    assert!(!github_https("https://github.com@other.example/org/repo"));
    assert!(!github_https("http://github.com/org/repo"));
}
