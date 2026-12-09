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

struct Options {
    workflow: PathBuf,
    resume: Option<String>,
}

fn options() -> Result<Option<Options>, String> {
    let mut args = std::env::args_os().skip(1);
    let mut workflow = None;
    let mut resume = None;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--help" | "-h") => return Ok(None),
            Some("--workflow") if workflow.is_none() => {
                workflow = Some(PathBuf::from(
                    args.next().ok_or("expected --workflow <path>")?,
                ));
            }
            Some("--resume") if resume.is_none() => {
                let ticket = args
                    .next()
                    .and_then(|value| value.into_string().ok())
                    .filter(|value| !value.is_empty() && !value.starts_with('-'))
                    .ok_or("expected --resume <ticket>")?;
                resume = Some(ticket);
            }
            _ => return Err("expected [--workflow <path>] [--resume <ticket>]".into()),
        }
    }
    Ok(Some(Options {
        workflow: workflow.unwrap_or_else(|| "WORKFLOW.md".into()),
        resume,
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

async fn run() -> Result<(), String> {
    let Some(options) = options()? else {
        println!("Usage: meloetta [--workflow <path>] [--resume <ticket>]");
        return Ok(());
    };
    let workflow = Workflow::load(&options.workflow)?;
    let config = &workflow.settings;
    let workspaces = Workspaces::new(&config.workspace.root, &config.workspace.source)
        .map_err(|error| format!("invalid workspace configuration: {error}"))?;
    if let Some(ticket) = options.resume {
        workspaces
            .resume_validation(&ticket)
            .map_err(|error| format!("cannot resume validation for {ticket}: {error}"))?;
        tracing::info!(event = "validation_resumed", issue_identifier = %ticket);
        return Ok(());
    }
    let repository = &config.tracker.provider.repository;
    let tracker_token = config.tracker.provider.token()?;
    let agent = Codex::new(
        config.codex.clone(),
        config.tracker.provider.token_name().into(),
    );
    let agent = if let Some(publication) = &config.github_publish {
        let token =
            std::env::var(TOKEN_ENV).map_err(|_| "GitHub publication credential is missing")?;
        agent.with_publisher(Publisher::new(
            repository,
            &publication.base,
            token,
            &tracker_token,
        )?)
    } else {
        agent
    };
    let agent = match &config.validation {
        Some(settings) => agent.with_validation(settings.clone()),
        None => agent,
    };
    let tracker = GitHub::new(repository, tracker_token)?;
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
