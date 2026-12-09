use meloetta::{
    adapters::{
        codex::Codex,
        github::{
            GitHub,
            publish::{Publisher, TOKEN_ENV},
        },
    },
    orchestrator::Orchestrator,
    workflow::Workflow,
    workspace::Workspaces,
};
use std::{path::PathBuf, process::ExitCode};
use tokio::{
    signal::unix::{SignalKind, signal},
    sync::watch,
};

fn workflow_arg() -> Result<Option<PathBuf>, String> {
    let mut args = std::env::args_os().skip(1);
    match args.next() {
        None => Ok(Some("WORKFLOW.md".into())),
        Some(flag) if flag == "--help" || flag == "-h" => Ok(None),
        Some(flag) if flag == "--workflow" => {
            let path = args
                .next()
                .filter(|_| args.next().is_none())
                .ok_or("expected --workflow <path>")?;
            Ok(Some(path.into()))
        }
        Some(_) => Err("expected --workflow <path>".into()),
    }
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

async fn run() -> Result<(), String> {
    let Some(path) = workflow_arg()? else {
        println!("Usage: meloetta [--workflow <path>]");
        return Ok(());
    };
    let workflow = Workflow::load(&path)?;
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
    let mut sigint = signal(SignalKind::interrupt()).map_err(|error| error.to_string())?;
    let mut sigterm = signal(SignalKind::terminate()).map_err(|error| error.to_string())?;
    let (shutdown, receiver) = watch::channel(false);
    let listener = tokio::spawn(async move {
        tokio::select! { _ = sigint.recv() => {}, _ = sigterm.recv() => {} }
        let _ = shutdown.send(true);
    });
    Orchestrator::new(workflow, workspaces, tracker, agent)
        .run(receiver)
        .await;
    listener.abort();
    Ok(())
}
