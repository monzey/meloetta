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
  local_handoff: 'success',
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
      <span class="metadata">{plural(props.row.turn_count, 'tour')}</span>
    </div>
  );
}

export function ResumeStatus(props) {
  return (
    <Show when={props.row.resume_reason}>
      <div class="status-block">
        <p class="status-row metadata">
          <Show when={props.row.resumed_from}><AgentBadge kind={props.row.resumed_from} /></Show>
          <span>{reason(props.row.resume_reason)}</span>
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
  return (
    <p class="status-row metadata">
      <Badge tone={statusTones[status()]}>{ciLabels[status()] ?? ciLabels.unknown}</Badge>
      <Show when={status() === 'pending' && !ci()?.run_url}><span>En attente du run CI</span></Show>
      <Show when={ci()?.observed_at}>
        <Timestamp value={ci().observed_at} now={props.now} />
      </Show>
      <Show when={props.showLink && ci()?.run_url}><a href={ci().run_url}>Run GitHub Actions</a></Show>
      <Show when={props.review?.awaiting_review}>
        <Badge tone="accent">En attente de remise en revue</Badge>
      </Show>
    </p>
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
