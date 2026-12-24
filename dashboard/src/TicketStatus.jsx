import { Show, createMemo } from 'solid-js';
import { absoluteTime, countdown, exactDuration, plural, relativeTime } from './format.js';
import { activityColumns, activityKinds, activityStatuses, agents, ciLabels, labels, reason } from './labels.js';

const phases = {
  running: { label: 'EN COURS', tone: 'info' },
  stopping: { label: 'ARRÊT EN COURS', tone: 'warning' },
  handing_off: { label: 'REMISE EN REVUE', tone: 'accent' },
};

const resultLabels = {
  review_ready: 'PR PRÊTE',
  local_handoff: 'COPIE REMISE',
  failed: 'ÉCHEC DÉFINITIF',
  retryable_failure: 'ÉCHEC',
  ci_waiting: 'CI EN COURS',
  published: 'PUBLIÉE',
  completed: 'TERMINÉE',
  cancelled: 'ANNULÉE',
  pr_merge_conflict: 'CONFLIT',
  agent_quota_exhausted: 'QUOTA',
  publication_pending: 'PUBLICATION',
};

export function resultBadgeLabel(event) {
  return resultLabels[event] ?? labels[event] ?? event;
}

export function activityText(step) {
  if (!step) return '';
  if (step.kind === 'command') return `$ ${step.summary}`;
  if (step.kind === 'tool') return `> ${step.summary}`;
  const label = activityColumns[step.kind] ?? activityKinds[step.kind] ?? step.kind;
  return `${label} · ${step.summary}`;
}

const statusTones = {
  pending: 'warning',
  running: 'info',
  success: 'success',
  completed: 'success',
  failed: 'failure',
};

const resultTones = {
  review_ready: 'success',
  completed: 'success',
  local_handoff: 'accent',
  published: 'info',
  ci_waiting: 'warning',
  publication_pending: 'warning',
  pr_merge_conflict: 'warning',
  agent_quota_exhausted: 'warning',
  retryable_failure: 'failure',
  failed: 'failure',
};

export function Badge(props) {
  return <span class="badge" data-tone={props.tone} data-agent={props.agent}>{props.children}</span>;
}

export function AgentBadge(props) {
  return <Badge agent={props.kind}>{agents[props.kind] ?? props.kind}</Badge>;
}

export function Timestamp(props) {
  const value = createMemo(() => Date.parse(props.value));
  const absolute = createMemo(() => absoluteTime(value()));
  return (
    <time datetime={props.value} title={absolute()}>
      {(props.absolute ? undefined : relativeTime(value(), props.now)) ?? absolute()}
    </time>
  );
}

export function AttemptStatus(props) {
  const phase = () => phases[props.row.phase] ?? phases.running;
  return (
    <div class="status-row">
      <Badge tone={phase().tone}>{phase().label}</Badge>
      <AgentBadge kind={props.row.agent_kind} />
      <span class="metadata">
        <Show when={props.detail}>Tentative {props.row.attempt} · </Show>
        <Show when={props.row.max_turns} fallback={plural(props.row.turn_count, 'tour')}>
          Tour {props.row.turn_count}/{props.row.max_turns}
        </Show>
      </span>
      <Show when={props.detail && props.row.session_id}>
        <span class="session">session · {props.row.session_id}</span>
      </Show>
    </div>
  );
}

export function ResumeStatus(props) {
  return (
    <Show when={props.row.resume_reason || props.row.quota_retry_at}>
      <div class="status-block">
        <p class="status-row metadata">
          <Show when={props.row.resumed_from}><AgentBadge kind={props.row.resumed_from} /></Show>
          <span>{reason(props.row.resume_reason ?? 'agent_quota_exhausted')}</span>
        </p>
        <Show when={props.row.quota_retry_at}>
          <p class="metadata">
            Nouvelle vérification le <Timestamp value={props.row.quota_retry_at} now={props.now} absolute />
          </p>
        </Show>
      </div>
    </Show>
  );
}

export function RetryStatus(props) {
  const remaining = () => (Date.parse(props.row.due_at) - props.now) / 1000;
  return (
    <div class="status-block">
      <div class="status-row">
        <Badge tone="warning">Relance (tentative {props.row.attempt})</Badge>
        <Show when={props.row.agent_kind}><AgentBadge kind={props.row.agent_kind} /></Show>
      </div>
      <p>{reason(props.row.reason)}</p>
      <p class="status-row metadata">
        <strong class="countdown" title={exactDuration(remaining())}>
          {remaining() > 0 ? countdown(remaining()) : 'Échéance atteinte'}
        </strong>
        <Timestamp value={props.row.due_at} now={props.now} absolute />
      </p>
    </div>
  );
}

export function ResultStatus(props) {
  if (props.compact) {
    const event = () => props.result.event;
    const ci = () => props.ci?.status;
    const showCi = () => ['review_ready', 'completed', 'ci_waiting', 'published'].includes(event());
    if (showCi() && (ci() === 'failed' || ci() === 'pending')) {
      return <Badge tone={statusTones[ci()]}>{ciLabels[ci()]}</Badge>;
    }
    return (
      <Badge tone={resultTones[event()]}>
        {resultBadgeLabel(event())}{showCi() && ci() === 'success' ? ' · CI OK' : ''}
      </Badge>
    );
  }
  return (
    <div class="status-block">
      <p class="status-row metadata">
        <Show when={props.prefix}><span>{props.prefix}</span></Show>
        <Badge tone={resultTones[props.result.event]}>{resultBadgeLabel(props.result.event)}</Badge>
        <Timestamp value={props.result.at} now={props.now} />
      </p>
      <Show when={props.result.reason}><p>{reason(props.result.reason)}</p></Show>
    </div>
  );
}

export function CiStatus(props) {
  const ci = () => props.review?.ci;
  const status = () => ci()?.status ?? 'unknown';
  if (props.compact) {
    const badge = () => <Badge tone={statusTones[status()]}>{ciLabels[status()] ?? ciLabels.unknown}</Badge>;
    return (
      <Show when={ci()}>
        <Show when={ci().run_url} fallback={badge()}>
          {(url) => <a class="ci-link" href={url()} title={ci().observed_at}>{badge()}</a>}
        </Show>
      </Show>
    );
  }
  return (
    <Show when={props.review}>
      <p class="status-row metadata">
        <Badge tone={statusTones[status()]}>{ciLabels[status()] ?? ciLabels.unknown}</Badge>
        <Show when={status() === 'pending' && !ci()?.run_url}><span>En attente du run CI</span></Show>
        <Show when={ci()?.observed_at}>
          <Timestamp value={ci().observed_at} now={props.now} />
        </Show>
        <Show when={props.review?.awaiting_review}>
          <Badge tone="accent">En attente de remise en revue</Badge>
        </Show>
      </p>
    </Show>
  );
}

export function ActivityHeading(props) {
  return (
    <div class="status-row metadata">
      <strong class="activity-kind">{activityColumns[props.step.kind] ?? activityKinds[props.step.kind] ?? props.step.kind}</strong>
      <Show when={props.step.status}>
        <Badge tone={statusTones[props.step.status]}>{activityStatuses[props.step.status] ?? props.step.status}</Badge>
      </Show>
      <Show when={props.step.at}><Timestamp value={props.step.at} now={props.now} /></Show>
    </div>
  );
}

export function CurrentActivity(props) {
  return (
    <Show when={props.step}>
      {(step) => (
        // biome-ignore lint/a11y/useSemanticElements: groupe de statut, pas un formulaire ; les tests exigent role=group
        <div class="current-activity" data-status={step().status} aria-label="Activité courante" role="group">
          <p class="activity-line">
            <span class="activity-command">{activityText(step())}</span>
            <Show when={step().at}><Timestamp value={step().at} now={props.now} /></Show>
          </p>
        </div>
      )}
    </Show>
  );
}

export function QueueStatus(props) {
  const row = () => props.row;
  const agent = () => row().agent_kind ?? row().last_attempt?.agent_kind;
  const phase = () => phases[row().phase] ?? phases.running;
  const remaining = () => (Date.parse(row().due_at) - props.now) / 1000;
  return (
    <span class="issue-badges">
      <Show when={agent()}>
        <AgentBadge kind={agent()} />
      </Show>
      <Show when={row().bucket === 'running'}>
        <Badge tone={phase().tone}>{phase().label}</Badge>
      </Show>
      <Show when={row().bucket === 'retrying'}>
        <Badge tone="warning">
          RELANCE ·{' '}
          <span title={exactDuration(remaining())}>{remaining() > 0 ? countdown(remaining()) : 'maintenant'}</span>
        </Badge>
      </Show>
      <Show when={!['running', 'retrying'].includes(row().bucket) && row().last_result}>
        <ResultStatus compact result={row().last_result} ci={row().review?.ci} />
      </Show>
    </span>
  );
}
