import { For, Show, createMemo } from 'solid-js';
import { duration, exactDuration, exactTokens, shortDuration, tokens } from './format.js';
import { agents } from './labels.js';
import { AgentBadge } from './TicketStatus.jsx';

const percent = new Intl.NumberFormat('fr', { style: 'percent', maximumFractionDigits: 1 });

function DurationMetric(props) {
  return (
    <div>
      <dt>{props.label}</dt>
      <dd title={exactDuration(props.value)}>{props.compact ? shortDuration(props.value) : duration(props.value)}</dd>
    </div>
  );
}

function TokenMetric(props) {
  return (
    <div>
      <dt>
        <Show when={props.segment}><span class="legend-dot" data-segment={props.segment} aria-hidden="true" /></Show>
        {props.label}
      </dt>
      <dd title={exactTokens(props.value)}>{tokens(props.value)}</dd>
    </div>
  );
}

function Counters(props) {
  return (
    <>
      <TokenMetric label="Total" value={props.usage.total_tokens} />
      <TokenMetric label="Entrée" value={props.usage.input_tokens} segment={props.legend && 'input'} />
      <TokenMetric label="Sortie" value={props.usage.output_tokens} segment={props.legend && 'output'} />
    </>
  );
}

function TokenSplit(props) {
  const ratio = createMemo(() => {
    const { input_tokens: input, output_tokens: output } = props.usage;
    if (input == null || output == null || input + output === 0) return undefined;
    return input / (input + output);
  });
  return (
    <div class="split-bar" aria-hidden="true">
      <Show when={ratio() !== undefined}>
        <span class="token-input" style={{ width: `${ratio() * 100}%` }} />
        <span class="token-output" />
      </Show>
    </div>
  );
}

function Totals(props) {
  return (
    <>
      <TokenSplit usage={props.usage} />
      <dl class="metrics" aria-label={props.label}>
        <Counters usage={props.usage} legend />
        <DurationMetric label="Durée cumulée" value={props.duration} compact={props.compact} />
      </dl>
    </>
  );
}

function TokenShare(props) {
  const ratio = () => props.tokens != null && props.total > 0 ? props.tokens / props.total : undefined;
  return (
    <div class="token-share">
      <span class="sr-only">Part du total de tokens</span>
      <strong>{ratio() === undefined ? '—' : percent.format(ratio())}</strong>
      <div class="share-track" aria-hidden="true">
        <Show when={ratio() !== undefined}>
          <span class="share-fill" style={{ width: `${ratio() * 100}%` }} data-agent={props.agent} />
        </Show>
      </div>
    </div>
  );
}

const agentOrder = ['antigravity', 'codex', 'claude', 'grok'];
const emptyUsage = { input_tokens: 0, output_tokens: 0, total_tokens: 0, seconds_running: 0 };

export default function Metrics(props) {
  const elapsed = createMemo(() =>
    props.live ? Math.max(0, props.now - Date.parse(props.snapshot.generated_at)) / 1000 : 0
  );
  const agentKinds = createMemo(() => {
    const present = new Set(Object.keys(props.snapshot.metrics_by_agent ?? {}));
    for (const kind of props.snapshot.workflow?.agents ?? []) present.add(kind);
    return agentOrder.filter((kind) => present.has(kind));
  });
  const part = () => props.part ?? 'all';

  return (
    <Show
      when={props.attempt}
      fallback={
        <>
          <Show when={part() !== 'agents'}>
            <section class="usage-panel usage-global" aria-labelledby={props.totalsId ?? 'metrics-global'}>
              <h2 id={props.totalsId ?? 'metrics-global'}><span class="desktop-only">Tokens cumulés</span><span class="mobile-label">Tokens ·</span></h2>
              <Totals
                usage={props.snapshot.agent_totals}
                duration={props.snapshot.agent_totals.seconds_running + elapsed() * props.snapshot.running.length}
                label="Compteurs globaux"
              />
              <span class="mobile-agents">{`· ${agentKinds().length} agent${agentKinds().length > 1 ? 's' : ''}`}</span>
            </section>
          </Show>
          <Show when={part() !== 'totals' && agentKinds().length > 0}>
            <section aria-labelledby={props.agentsId ?? 'metrics-by-agent'}>
              <h2 id={props.agentsId ?? 'metrics-by-agent'}>Agents ({agentKinds().length}) <span class="share-label">Part tokens</span></h2>
              <div class="agent-breakdown">
                <For each={agentKinds()}>
                  {(kind) => {
                    const usage = () => props.snapshot.metrics_by_agent?.[kind] ?? emptyUsage;
                    const activeCount = createMemo(() => props.snapshot.running.filter((row) => row.agent_kind === kind).length);
                    return (
                      <div class="agent-metrics">
                        <div class="agent-metrics-heading">
                          <h3><AgentBadge kind={kind} /></h3>
                          <TokenShare agent={kind} tokens={usage().total_tokens} total={props.snapshot.agent_totals.total_tokens} />
                        </div>
                        <Totals
                          usage={usage()}
                          duration={usage().seconds_running + elapsed() * activeCount()}
                          label={`Compteurs ${agents[kind] ?? kind}`}
                          compact
                        />
                      </div>
                    );
                  }}
                </For>
              </div>
            </section>
          </Show>
        </>
      }
    >
      {(attempt) => (
        <>
          <dl class="attempt-metrics metric-grid" aria-label="Durée de la tentative">
            <DurationMetric label="DURÉE" value={attempt().seconds_running + elapsed()} />
            <Show when={attempt().tokens} fallback={<p class="metadata">Aucun compteur de tokens reçu.</p>}>
              {(usage) => (
                <>
                  <TokenMetric label="ENTRÉE" value={usage().input_tokens} />
                  <TokenMetric label="SORTIE" value={usage().output_tokens} />
                  <TokenMetric label="TOTAL" value={usage().total_tokens} />
                </>
              )}
            </Show>
          </dl>
        </>
      )}
    </Show>
  );
}

export function TelemetryCard(props) {
  const kinds = createMemo(() => [
    ...new Set([...Object.keys(props.snapshot.metrics_by_agent ?? {}), ...(props.snapshot.workflow?.agents ?? [])]),
  ]);
  const total = () => props.snapshot.agent_totals;
  const elapsed = () => (props.live ? Math.max(0, props.now - Date.parse(props.snapshot.generated_at)) / 1000 : 0);
  return (
    <button
      type="button"
      class="kpi-card kpi-telemetry"
      aria-expanded={props.open}
      aria-controls="telemetry"
      onClick={props.toggle}
    >
      <span class="telemetry-head">
        <span class="kpi-label">⚙ Agents &amp; Tokens</span>
        <span class="telemetry-trigger-label">
          Système <i>⌄</i>
        </span>
      </span>
      <span class="kpi-value-row">
        <strong title={exactTokens(total().total_tokens)}>{tokens(total().total_tokens)}</strong>
        <span class="kpi-sub">
          {duration(total().seconds_running + elapsed() * props.snapshot.running.length)} · {kinds().length} agents
        </span>
      </span>
      <span class="telemetry-bar">
        <For each={kinds()}>
          {(kind) => (
            <span
              class="telemetry-seg"
              data-agent={kind}
              style={{ flex: props.snapshot.metrics_by_agent?.[kind]?.total_tokens ?? 0 }}
            />
          )}
        </For>
      </span>
    </button>
  );
}
