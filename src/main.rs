use meloetta::{
    adapters::{
        codex::Codex,
        github::{
            GitHub,
            publish::{Publisher, TOKEN_ENV},
        },
    },
    dashboard,
    orchestrator::Orchestrator,
    workflow::Workflow,
    workspace::Workspaces,
};
use std::{ffi::OsString, io, net::SocketAddr, path::PathBuf, process::ExitCode};
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    sync::watch,
};

struct Args {
    workflow: PathBuf,
    port: Option<u16>,
}

fn args(mut args: impl Iterator<Item = OsString>) -> Result<Option<Args>, String> {
    let mut workflow = None;
    let mut port = None;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--help" | "-h") => return Ok(None),
            Some("--workflow") if workflow.is_none() => {
                workflow = Some(PathBuf::from(
                    args.next().ok_or("expected --workflow <path>")?,
                ));
            }
            Some("--port") if port.is_none() => {
                port = Some(
                    args.next()
                        .as_deref()
                        .and_then(|value| value.to_str())
                        .and_then(|value| value.parse::<u16>().ok())
                        .ok_or("expected --port <0..65535>")?,
                );
            }
            _ => return Err("Usage: meloetta [--workflow <path>] [--port <0..65535>]".into()),
        }
    }
    Ok(Some(Args {
        workflow: workflow.unwrap_or_else(|| "WORKFLOW.md".into()),
        port,
    }))
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .json()
        .with_current_span(false)
        .with_span_list(false)
        .with_writer(std::io::stderr)
        .init();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            tracing::error!(event = "startup_failed", %reason);
            ExitCode::FAILURE
        }
    }
}

fn configure(workflow: &Workflow) -> Result<(Workspaces, GitHub, Codex), String> {
    let config = &workflow.settings;
    let repository = &config.tracker.provider.repository;
    let tracker_token = config.tracker.provider.token()?;
    let agent = Codex::new(
        config.codex.clone(),
        config.tracker.provider.token_name().into(),
    );
    let agent = if let Some(publication) = &config.github_publish {
        let token =
            std::env::var(TOKEN_ENV).map_err(|_| "GitHub publication credential is missing")?;
        let mut publisher = Publisher::new(repository, &publication.base, token, &tracker_token)?;
        if let Some(review) = &publication.review {
            publisher = publisher.with_review(review.clone());
        }
        agent.with_publisher(publisher)
    } else {
        agent
    };
    let tracker = GitHub::new(repository, tracker_token)?;
    let workspaces = Workspaces::new(&config.workspace.root, &config.workspace.source)
        .map_err(|error| format!("invalid workspace configuration: {error}"))?;
    Ok((workspaces, tracker, agent))
}

fn dashboard_listener(
    listener: io::Result<Option<TcpListener>>,
) -> Option<(TcpListener, SocketAddr)> {
    match listener.and_then(|listener| {
        listener
            .map(|listener| {
                let address = listener.local_addr()?;
                Ok((listener, address))
            })
            .transpose()
    }) {
        Ok(listener) => listener,
        Err(error) => {
            tracing::error!(event = "dashboard_failed", %error);
            None
        }
    }
}

async fn run() -> Result<(), String> {
    let Some(args) = args(std::env::args_os().skip(1))? else {
        println!("Usage: meloetta [--workflow <path>] [--port <0..65535>]");
        return Ok(());
    };
    let mut orchestrator = Orchestrator::from_workflow(args.workflow, configure)?;
    let http = dashboard::bind(args.port.or(orchestrator.dashboard_port())).await;
    let mut sigint = signal(SignalKind::interrupt()).map_err(|error| error.to_string())?;
    let mut sigterm = signal(SignalKind::terminate()).map_err(|error| error.to_string())?;
    let (shutdown, receiver) = watch::channel(false);
    let listener = tokio::spawn(async move {
        tokio::select! { _ = sigint.recv() => {}, _ = sigterm.recv() => {} }
        let _ = shutdown.send(true);
    });
    let server = if let Some((http, address)) = dashboard_listener(http) {
        let router = orchestrator.enable_dashboard().router();
        tracing::info!(event = "dashboard_listening", url = %format_args!("http://{address}"));
        Some(tokio::spawn(async move {
            if let Err(error) = axum::serve(http, router).await {
                tracing::error!(event = "dashboard_failed", %error);
            }
        }))
    } else {
        None
    };
    orchestrator.run(receiver).await;
    if let Some(server) = server {
        server.abort();
    }
    listener.abort();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_bind_error_leaves_the_server_disabled() {
        let error = std::io::Error::from(std::io::ErrorKind::AddrInUse);
        assert!(dashboard_listener(Err(error)).is_none());
    }

    #[tokio::test]
    async fn dashboard_is_disabled_without_a_port() {
        let defaults = args(std::iter::empty()).unwrap().unwrap();
        assert!(dashboard::bind(defaults.port).await.unwrap().is_none());
    }

    #[test]
    fn ephemeral_cli_port_overrides_workflow_port() {
        let parsed = args(
            ["--port", "0", "--workflow", "alternate.md"]
                .map(OsString::from)
                .into_iter(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(parsed.workflow, PathBuf::from("alternate.md"));
        assert_eq!(parsed.port.or(Some(4321)), Some(0));
        for port in ["-1", "65536", "bad"] {
            assert!(args(["--port", port].map(OsString::from).into_iter()).is_err());
        }
    }

    #[test]
    fn workflow_preflight_rejects_an_unresolved_tracker_credential_at_startup() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("WORKFLOW.md");
        std::fs::write(
            &path,
            "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $MELOETTA_UNSET_TEST_CREDENTIAL\n  required_labels: [test]\nworkspace:\n  root: copies\n  source: .\n---\n",
        )
        .unwrap();
        let error = Orchestrator::from_workflow(path, configure).err().unwrap();
        assert_eq!(error, "tracker credential is missing");
    }
}
