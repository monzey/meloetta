use futures_util::future::Either;
use meloetta::{
    adapters::{
        WorkflowTracker,
        antigravity::Antigravity,
        claude::Claude,
        codex::Codex,
        github::{
            GitHub,
            project::GitHubProject,
            publish::{HEAD_TOKEN_ENV, Publisher, TOKEN_ENV},
        },
        grok::Grok,
        ntfy::NtfyNotifier,
        publication::request_publication,
    },
    agent::{
        Agent, BlockedReport, MergeConflict, ReadyReview, ReviewCheck, ReviewOutcome, ReviewTarget,
        Run, SecretRedactor, SessionEvent,
    },
    dashboard,
    orchestrator::{DrainHandle, Notifier, Orchestrator},
    tracker::Ticket,
    workflow::{AgentKind, Provider, Workflow},
    workspace::Workspaces,
};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    io,
    net::SocketAddr,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::Duration,
};
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    sync::{mpsc, oneshot, watch},
    task::JoinHandle,
};

const USAGE: &str = "Usage: meloetta [<workflow-path> | --workflow <path> ...] [--port <0..65535>] [--max-concurrent-agents <count>]";

struct Args {
    workflows: Vec<PathBuf>,
    port: Option<u16>,
    limit: Option<usize>,
}

enum Command {
    Run(Args),
    Help,
    Version,
}

fn args(mut args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut workflows = Vec::new();
    let mut has_positional = false;
    let mut port = None;
    let mut limit = None;
    while let Some(argument) = args.next() {
        let (path, positional) = match argument.to_str() {
            Some("--help" | "-h") => return Ok(Command::Help),
            Some("--version" | "-V") => return Ok(Command::Version),
            Some("--workflow") => (args.next().ok_or("expected --workflow <path>")?, false),
            Some("--port") if port.is_none() => {
                port = Some(
                    args.next()
                        .as_deref()
                        .and_then(|value| value.to_str())
                        .and_then(|value| value.parse::<u16>().ok())
                        .ok_or("expected --port <0..65535>")?,
                );
                continue;
            }
            Some("--max-concurrent-agents") if limit.is_none() => {
                limit = Some(
                    args.next()
                        .as_deref()
                        .and_then(|value| value.to_str())
                        .and_then(|value| value.parse::<usize>().ok())
                        .filter(|value| (1..=tokio::sync::Semaphore::MAX_PERMITS).contains(value))
                        .ok_or("expected --max-concurrent-agents <positive count>")?,
                );
                continue;
            }
            _ if !argument.as_encoded_bytes().starts_with(b"-") => (argument, true),
            _ => return Err(USAGE.into()),
        };
        if !workflows.is_empty() && (has_positional || positional) {
            return Err(if has_positional && positional {
                "multiple workflow paths provided"
            } else {
                "cannot combine a positional workflow path with --workflow"
            }
            .into());
        }
        has_positional = positional;
        workflows.push(PathBuf::from(path));
    }
    if workflows.is_empty() {
        workflows.push("WORKFLOW.md".into());
    }
    Ok(Command::Run(Args {
        workflows,
        port,
        limit,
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

struct WorkflowAgents {
    secrets: SecretRedactor,
    codex: Option<Codex>,
    antigravity: Option<Antigravity>,
    grok: Option<Grok>,
    claude: Option<Claude>,
    publisher: Option<Arc<Publisher>>,
}

impl Agent for WorkflowAgents {
    fn diagnostic_secrets(&self) -> SecretRedactor {
        self.secrets.clone()
    }

    fn supports_publication(&self, kind: AgentKind) -> bool {
        match kind {
            AgentKind::Codex => self
                .codex
                .as_ref()
                .is_some_and(|agent| agent.supports_publication(kind)),
            AgentKind::Antigravity => self
                .antigravity
                .as_ref()
                .is_some_and(|agent| agent.supports_publication(kind)),
            AgentKind::Grok => self
                .grok
                .as_ref()
                .is_some_and(|agent| agent.supports_publication(kind)),
            AgentKind::Claude => self
                .claude
                .as_ref()
                .is_some_and(|agent| agent.supports_publication(kind)),
            AgentKind::Unknown => false,
        }
    }

    async fn pull_closed(&self, url: &str) -> Result<bool, String> {
        match &self.publisher {
            Some(publisher) => publisher.pull_closed(url).await,
            None => Ok(false),
        }
    }

    async fn ready_reviews(&self) -> Result<Vec<ReadyReview>, String> {
        match &self.publisher {
            Some(publisher) => publisher.ready_reviews().await,
            None => Ok(Vec::new()),
        }
    }

    async fn check_ready_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
        reactivating: bool,
    ) -> ReviewOutcome {
        match &self.publisher {
            Some(publisher) => {
                publisher
                    .check_ready_review(ticket, cwd, target, reactivating)
                    .await
            }
            None => ReviewOutcome::Blocked,
        }
    }

    async fn reactivate_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
        conflict: Option<&MergeConflict>,
    ) -> Result<bool, ReviewOutcome> {
        match &self.publisher {
            Some(publisher) => {
                publisher
                    .reactivate_review(ticket, cwd, target, conflict)
                    .await
            }
            None => Err(ReviewOutcome::Blocked),
        }
    }

    async fn inspect_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
    ) -> Option<ReviewCheck> {
        Some(
            self.publisher
                .as_ref()?
                .inspect_review(ticket, cwd, target)
                .await,
        )
    }

    async fn follow_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
    ) -> Option<ReviewCheck> {
        let publisher = self
            .publisher
            .as_deref()
            .filter(|publisher| publisher.review_enabled())?;
        Some(publisher.follow_review(ticket, cwd, target).await)
    }

    async fn sync_review_base(
        &self,
        cwd: &Path,
        conflict: &MergeConflict,
    ) -> Result<String, String> {
        let publisher = self
            .publisher
            .as_deref()
            .filter(|publisher| publisher.review_enabled())
            .ok_or("base synchronization is unavailable")?;
        publisher.sync_review_base(cwd, conflict).await
    }

    async fn report_blocked(&self, ticket: &Ticket, report: &BlockedReport) -> Result<(), String> {
        match self.publisher.as_deref() {
            Some(publisher) => publisher.report_blocked(ticket, report).await,
            None => Ok(()),
        }
    }

    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = meloetta::agent::Outcome> + Send + 'static {
        match run.agent_kind {
            AgentKind::Codex => Either::Left(Either::Left(
                self.codex
                    .as_ref()
                    .expect("configured Codex")
                    .run(run, stop, events),
            )),
            AgentKind::Antigravity => Either::Left(Either::Right(
                self.antigravity
                    .as_ref()
                    .expect("configured Antigravity")
                    .run(run, stop, events),
            )),
            AgentKind::Grok => Either::Right(Either::Left(
                self.grok
                    .as_ref()
                    .expect("configured Grok")
                    .run(run, stop, events),
            )),
            AgentKind::Claude => Either::Right(Either::Right(
                self.claude
                    .as_ref()
                    .expect("configured Claude")
                    .run(run, stop, events),
            )),
            AgentKind::Unknown => unreachable!("agent preferences are validated"),
        }
    }
}

type ConfiguredIntegrations = (
    Workspaces,
    WorkflowTracker,
    WorkflowAgents,
    Option<Arc<dyn Notifier>>,
);

fn configure(workflow: &Workflow) -> Result<ConfiguredIntegrations, String> {
    configure_with_credentials(workflow, None)
}

fn credential_names(workflow: &Workflow) -> impl Iterator<Item = String> {
    std::iter::once(workflow.settings.tracker.provider.token_name().into())
        .chain(workflow.settings.notification_secret_envs())
}

fn configure_with_credentials(
    workflow: &Workflow,
    instance_credentials: Option<&BTreeSet<String>>,
) -> Result<ConfiguredIntegrations, String> {
    let config = &workflow.settings;
    let repository = config.tracker.issue_repository();
    let tracker_secret = config.tracker.provider.token_name();
    let removed_envs = if let Some(names) = instance_credentials {
        if credential_names(workflow).any(|name| !names.contains(&name)) {
            return Err(
                "adding a credential variable requires restarting a multi-workflow instance".into(),
            );
        }
        names.iter().cloned().collect()
    } else {
        config.notification_secret_envs()
    };
    let mut antigravity = config
        .agent
        .preference()
        .any(|kind| kind == AgentKind::Antigravity)
        .then(|| {
            Antigravity::new(&config.antigravity, tracker_secret)
                .map(|agent| agent.with_removed_envs(removed_envs.clone()))
        })
        .transpose()?;
    let mut grok = config
        .agent
        .preference()
        .any(|kind| kind == AgentKind::Grok)
        .then(|| {
            Grok::new(&config.grok, tracker_secret)
                .map(|agent| agent.with_removed_envs(removed_envs.clone()))
        })
        .transpose()?;
    let mut codex = config
        .agent
        .preference()
        .any(|kind| kind == AgentKind::Codex)
        .then(|| {
            Codex::new(config.codex.clone(), tracker_secret.into())
                .with_removed_envs(removed_envs.clone())
        });
    let mut claude = config
        .agent
        .preference()
        .any(|kind| kind == AgentKind::Claude)
        .then(|| {
            Claude::new(&config.claude, tracker_secret)
                .map(|agent| agent.with_removed_envs(removed_envs.clone()))
        })
        .transpose()?;
    let resolved_ntfy = config
        .notifications
        .as_ref()
        .and_then(|notifications| notifications.ntfy.as_ref())
        .map(|ntfy| ntfy.resolve())
        .transpose()?;
    let tracker_token = config.tracker.provider.token()?;
    let mut extra_secrets: Vec<String> = [
        "OPENAI_API_KEY",
        "XAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "CLAUDE_CODE_OAUTH_TOKEN",
    ]
    .into_iter()
    .filter_map(|name| std::env::var(name).ok())
    .collect();
    if let Some(ntfy) = &resolved_ntfy {
        extra_secrets.extend(NtfyNotifier::secret_values(ntfy));
    }
    let notifier: Option<Arc<dyn Notifier>> = resolved_ntfy
        .map(|ntfy| NtfyNotifier::new(ntfy).map(|notifier| Arc::new(notifier) as Arc<dyn Notifier>))
        .transpose()?;
    let mut secrets = vec![tracker_token.clone()];
    secrets.extend(extra_secrets.iter().cloned());
    let publisher = if let Some(publication) = &config.github_publish {
        let token =
            std::env::var(TOKEN_ENV).map_err(|_| "GitHub publication credential is missing")?;
        secrets.push(token.clone());
        let head = publication.head_repository(repository);
        let head_token = if head.eq_ignore_ascii_case(publication.repository(repository)) {
            None
        } else {
            match std::env::var(HEAD_TOKEN_ENV) {
                Ok(value) => {
                    secrets.push(value.clone());
                    extra_secrets.push(value.clone());
                    Some(value)
                }
                Err(std::env::VarError::NotPresent) => None,
                Err(_) => return Err("invalid GitHub head credential".into()),
            }
        };
        let mut publisher = Publisher::new(
            publication.repository(repository),
            &publication.base,
            token,
            &tracker_token,
        )?
        .with_head_repository(head, head_token)?
        .with_tracker_repository(repository)?
        .with_policy(publication.branches.clone(), &config.workspace.root)?
        .with_log_secrets(extra_secrets);
        if let Some(review) = &publication.review {
            publisher = publisher.with_review(review.clone());
        }
        if let Some(blocked) = &publication.blocked {
            publisher = publisher.with_blocked(blocked.clone());
        }
        if config.tracker.kind == meloetta::workflow::TrackerKind::GitHubProject {
            publisher = publisher.with_project_states(
                config.tracker.active_states.clone(),
                config.tracker.terminal_states.clone(),
            );
        }
        let publisher = Arc::new(publisher);
        antigravity = antigravity.map(|agent| agent.with_publisher(publisher.clone()));
        grok = grok.map(|agent| agent.with_publisher(publisher.clone()));
        claude = claude.map(|agent| agent.with_publisher(publisher.clone()));
        codex = codex.map(|agent| agent.with_publisher(publisher.clone()));
        Some(publisher)
    } else {
        None
    };
    let tracker = match &config.tracker.provider {
        Provider::GitHub(provider) => WorkflowTracker::GitHub(Box::new(
            GitHub::new(&provider.repository, tracker_token)?
                .with_assignee(provider.assignee.clone()),
        )),
        Provider::GitHubProject(provider) => WorkflowTracker::GitHubProject(Box::new(
            GitHubProject::new(provider.clone(), tracker_token)?,
        )),
    };
    let workspaces = Workspaces::new(&config.workspace.root, &config.workspace.source)
        .map_err(|error| format!("invalid workspace configuration: {error}"))?
        .with_hooks(config.hooks.clone())
        .with_removed_env(tracker_secret)
        .with_removed_envs(removed_envs);
    let workspaces = match &publisher {
        Some(publisher) => workspaces.with_base_sync(publisher.clone()),
        None => workspaces,
    };
    Ok((
        workspaces,
        tracker,
        WorkflowAgents {
            secrets: SecretRedactor::new(secrets),
            codex,
            antigravity,
            grok,
            claude,
            publisher,
        },
        notifier,
    ))
}

fn load_workflows(
    paths: Vec<PathBuf>,
) -> Result<Vec<Orchestrator<WorkflowTracker, WorkflowAgents>>, String> {
    if paths.len() == 1 {
        return paths
            .into_iter()
            .map(|path| Orchestrator::from_workflow_with_notifier(path, configure))
            .collect();
    }
    let mut names = BTreeSet::new();
    for path in &paths {
        let workflow = Workflow::load(path)
            .map_err(|error| format!("workflow '{}': {error}", path.display()))?;
        names.extend(credential_names(&workflow));
    }
    let names = Arc::new(names);
    paths
        .into_iter()
        .map(|path| {
            let names = names.clone();
            let display = path.display().to_string();
            Orchestrator::from_workflow_with_notifier(path, move |workflow| {
                configure_with_credentials(workflow, Some(&names))
            })
            .map_err(|error| format!("workflow '{display}': {error}"))
        })
        .collect()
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

fn listen_for_signals(
    drain: DrainHandle,
    shutdown: watch::Sender<bool>,
) -> io::Result<JoinHandle<()>> {
    let mut sigint = signal(SignalKind::interrupt())?;
    let mut sigterm = signal(SignalKind::terminate())?;
    let mut sigusr1 = signal(SignalKind::user_defined1())?;
    Ok(tokio::spawn(async move {
        loop {
            tokio::select! {
                biased;
                _ = sigint.recv() => break,
                _ = sigterm.recv() => break,
                _ = sigusr1.recv() => drain.request(),
            }
        }
        let _ = shutdown.send(true);
    }))
}

async fn run() -> Result<(), String> {
    let mut command_line = std::env::args_os().skip(1).peekable();
    if command_line
        .peek()
        .is_some_and(|argument| argument == "agent-tool")
    {
        command_line.next();
        return match command_line.collect::<Vec<_>>().as_slice() {
            [socket, tool, arguments] => {
                let tool = tool.to_str().ok_or("expected a UTF-8 tool name")?;
                let arguments = arguments.to_str().ok_or("expected a UTF-8 JSON object")?;
                let reply =
                    request_publication(std::path::Path::new(socket), tool, arguments).await?;
                println!("{reply}");
                Ok(())
            }
            _ => Err("Usage: meloetta agent-tool <socket> <tool> '<JSON>'".into()),
        };
    }
    let args = match args(command_line)? {
        Command::Run(args) => args,
        Command::Help => {
            println!(
                "{USAGE}\n       meloetta (--version | -V)\n\n\
                 Without a workflow path, meloetta uses ./WORKFLOW.md.\n\
                 Repeat --workflow to load several files."
            );
            return Ok(());
        }
        Command::Version => {
            println!("meloetta {}", env!("MELOETTA_VERSION"));
            return Ok(());
        }
    };
    let mut workflows = load_workflows(args.workflows)?;
    let drain = Orchestrator::coordinate(&mut workflows, args.limit)?;
    let port = if args.port.is_some() {
        args.port
    } else {
        let mut ports = workflows.iter().filter_map(Orchestrator::dashboard_port);
        let port = ports.next();
        if ports.any(|other| Some(other) != port) {
            return Err("workflows have different dashboard ports; specify --port".into());
        }
        port
    };
    let (shutdown, mut receiver) = watch::channel(false);
    let listener =
        listen_for_signals(drain.clone(), shutdown).map_err(|error| error.to_string())?;
    let http = dashboard::bind(port).await;
    let server = if let Some((http, address)) = dashboard_listener(http) {
        let router = if workflows.len() == 1 {
            workflows[0].enable_dashboard().router()
        } else {
            dashboard::workflows_router(workflows.iter_mut().map(|workflow| {
                let path = workflow.workflow_path().to_path_buf();
                let tracker = workflow.tracker_scope().into_owned();
                let agents = workflow.agent_chain();
                let slots_configured = workflow.configured_slots();
                let instance_slots = workflow.instance_slots();
                dashboard::WorkflowSurface {
                    path,
                    tracker,
                    agents,
                    slots_configured,
                    instance_slots,
                    dashboard: workflow.enable_dashboard(),
                }
            }))
        };
        let (stop_http, stopped) = oneshot::channel();
        tracing::info!(event = "dashboard_listening", url = %format_args!("http://{address}"));
        let task = tokio::spawn(async move {
            if let Err(error) = axum::serve(http, router)
                .with_graceful_shutdown(async {
                    let _ = stopped.await;
                })
                .await
            {
                tracing::error!(event = "dashboard_failed", %error);
            }
        });
        Some((stop_http, task))
    } else {
        None
    };
    futures_util::future::join_all(
        workflows
            .into_iter()
            .map(|workflow| workflow.run(receiver.clone())),
    )
    .await;
    if let Some((stop_http, mut server)) = server {
        if drain.is_requested() && !*receiver.borrow() {
            // Let the idle drain's HTTP acknowledgement reach the client.
            let _ = stop_http.send(());
            tokio::select! {
                biased;
                _ = receiver.wait_for(|requested| *requested) => {}
                _ = tokio::time::timeout(Duration::from_secs(1), &mut server) => {}
            }
        }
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
        let Command::Run(defaults) = args(std::iter::empty()).unwrap() else {
            panic!("expected service arguments");
        };
        assert!(dashboard::bind(defaults.port).await.unwrap().is_none());
    }

    #[test]
    fn ephemeral_cli_port_overrides_workflow_port() {
        for arguments in [
            &["--port", "0", "--workflow", "alternate.md"][..],
            &["alternate.md", "--port", "0"][..],
        ] {
            let Command::Run(parsed) = args(arguments.iter().map(OsString::from)).unwrap() else {
                panic!("expected service arguments");
            };
            assert_eq!(parsed.workflows, [PathBuf::from("alternate.md")]);
            assert_eq!(parsed.port.or(Some(4321)), Some(0));
        }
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
        let error = Orchestrator::from_workflow_with_notifier(path, configure)
            .err()
            .unwrap();
        assert_eq!(error, "tracker credential is missing");
    }

    #[test]
    fn ntfy_preflight_rejects_an_unset_url_env_var_at_startup() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("WORKFLOW.md");
        std::fs::write(
            &path,
            "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $MELOETTA_UNSET_TEST_CREDENTIAL\n  required_labels: [test]\nworkspace:\n  root: copies\n  source: .\nnotifications:\n  ntfy:\n    url: $MELOETTA_UNSET_NTFY_URL\n---\n",
        )
        .unwrap();
        let error = Orchestrator::from_workflow_with_notifier(path, configure)
            .err()
            .unwrap();
        assert!(error.contains("notifications.ntfy.url"), "{error}");
        assert!(error.contains("MELOETTA_UNSET_NTFY_URL"), "{error}");
    }

    #[test]
    fn antigravity_preflight_names_the_unavailable_executable() {
        let directory = tempfile::tempdir().unwrap();
        let not_executable = directory.path().join("not-executable");
        std::fs::write(&not_executable, "").unwrap();
        for executable in [not_executable, directory.path().join("missing")] {
            let workflow = Workflow::parse(&format!(
                "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $MELOETTA_UNSET_TEST_CREDENTIAL\n  required_labels: [test]\nworkspace:\n  root: copies\n  source: .\nagent:\n  kind: antigravity\nantigravity:\n  executable: {}\n---\n",
                executable.display(),
            )).unwrap();
            let error = configure(&workflow).err().unwrap();
            assert!(error.contains("Antigravity executable is unavailable"));
            assert!(error.contains(executable.to_str().unwrap()));
        }
    }

    #[test]
    fn grok_preflight_names_the_unavailable_executable() {
        let directory = tempfile::tempdir().unwrap();
        let not_executable = directory.path().join("not-executable");
        std::fs::write(&not_executable, "").unwrap();
        for executable in [not_executable, directory.path().join("missing")] {
            for selection in [
                "agent:\n  kind: grok\n",
                "agent:\n  kind: codex\n  fallback: [grok]\n",
            ] {
                let workflow = Workflow::parse(&format!(
                    "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $MELOETTA_UNSET_TEST_CREDENTIAL\n  required_labels: [test]\nworkspace:\n  root: copies\n  source: .\n{selection}grok:\n  executable: {}\n---\n",
                    executable.display(),
                ))
                .unwrap();
                let error = configure(&workflow).err().unwrap();
                assert!(error.contains("Grok executable is unavailable"));
                assert!(error.contains(executable.to_str().unwrap()));
            }
        }
    }
    #[test]
    fn claude_preflight_rejects_an_unavailable_primary_or_fallback() {
        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join("not-executable");
        std::fs::write(&executable, "").unwrap();
        for selection in ["  kind: claude\n", "  fallback: [claude]\n"] {
            let workflow = Workflow::parse(&format!(
                "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $MELOETTA_UNSET_TEST_CREDENTIAL\n  required_labels: [test]\nworkspace:\n  root: copies\n  source: .\nagent:\n{selection}claude:\n  executable: {}\n---\n",
                executable.display(),
            ))
            .unwrap();
            let error = configure(&workflow).err().unwrap();
            assert!(
                error.contains("Claude executable is unavailable"),
                "{error}"
            );
            assert!(error.contains(executable.to_str().unwrap()));
        }
    }

    #[test]
    fn github_project_workflow_preflight_and_multi_workflow_scopes() {
        let directory = tempfile::tempdir().unwrap();
        let src_a = directory.path().join("src-a");
        let src_b = directory.path().join("src-b");
        let src_c = directory.path().join("src-c");
        for dir in [&src_a, &src_b, &src_c] {
            std::fs::create_dir_all(dir).unwrap();
            for args in [
                &["init", "-q"][..],
                &["config", "user.email", "test@example.com"][..],
                &["config", "user.name", "Test"][..],
                &["commit", "--allow-empty", "-q", "-m", "init"][..],
            ] {
                assert!(
                    std::process::Command::new("git")
                        .current_dir(dir)
                        .args(args)
                        .status()
                        .unwrap()
                        .success()
                );
            }
        }

        // Unset credential is rejected on github_project just like github
        let missing_path = directory.path().join("missing.md");
        std::fs::write(
            &missing_path,
            format!(
                "---\ntracker:\n  kind: github_project\n  provider:\n    owner: monzey\n    project_number: 3\n    repository: monzey/rotom\n    token: $MELOETTA_UNSET_PROJECT_TOKEN\n  active_states: [Todo]\n  terminal_states: [Done]\nworkspace:\n  root: copies-missing\n  source: {}\n---\n",
                src_a.display()
            ),
        )
        .unwrap();
        let error = Orchestrator::from_workflow_with_notifier(missing_path, configure)
            .err()
            .unwrap();
        assert_eq!(error, "tracker credential is missing");

        // Credential name extraction covers github_project for secret stripping
        let wf_project_a = Workflow::parse(&format!(
            "---\ntracker:\n  kind: github_project\n  provider:\n    owner: monzey\n    project_number: 3\n    repository: monzey/rotom\n    token: $MELOETTA_PROJECT_SECRET_A\n  active_states: [Todo, In Progress]\n  terminal_states: [Done]\nworkspace:\n  root: copies-a\n  source: {}\n---\n",
            src_a.display()
        ))
        .unwrap();
        let names: Vec<String> = credential_names(&wf_project_a).collect();
        assert!(names.contains(&"MELOETTA_PROJECT_SECRET_A".to_string()));

        // Coexistence: github + two github_project workflows sharing the same board on distinct repos
        let p1 = directory.path().join("wf-issues.md");
        let p2 = directory.path().join("wf-proj-rotom.md");
        let p3 = directory.path().join("wf-proj-bonsly.md");
        std::fs::write(
            &p1,
            format!(
                "---\ntracker:\n  kind: github\n  provider:\n    repository: monzey/meloetta\n    token: $PATH\n  required_labels: [meloetta]\nworkspace:\n  root: copies-1\n  source: {}\n---\n",
                src_a.display()
            ),
        )
        .unwrap();
        std::fs::write(
            &p2,
            format!(
                "---\ntracker:\n  kind: github_project\n  provider:\n    owner: monzey\n    project_number: 3\n    repository: monzey/rotom\n    token: $PATH\n  active_states: [Todo]\n  terminal_states: [Done]\nworkspace:\n  root: copies-2\n  source: {}\n---\n",
                src_b.display()
            ),
        )
        .unwrap();
        std::fs::write(
            &p3,
            format!(
                "---\ntracker:\n  kind: github_project\n  provider:\n    owner: monzey\n    project_number: 3\n    repository: monzey/bonsly\n    token: $PATH\n  active_states: [Todo]\n  terminal_states: [Done]\nworkspace:\n  root: copies-3\n  source: {}\n---\n",
                src_c.display()
            ),
        )
        .unwrap();

        let workflows = load_workflows(vec![p1, p2, p3]).unwrap();
        assert_eq!(workflows.len(), 3);
        assert_eq!(workflows[0].tracker_scope().as_ref(), "monzey/meloetta");
        assert_eq!(
            workflows[1].tracker_scope().as_ref(),
            "github_project:monzey/3/monzey/rotom"
        );
        assert_eq!(
            workflows[2].tracker_scope().as_ref(),
            "github_project:monzey/3/monzey/bonsly"
        );
    }
}
