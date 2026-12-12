import { For, Show, createMemo } from 'solid-js';
import { duration, exactDuration, exactTokens, tokens } from './format.js';
import { agents } from './labels.js';
import { AgentBadge } from './TicketStatus.jsx';

const percent = new Intl.NumberFormat('fr', { style: 'percent', maximumFractionDigits: 1 });

function DurationMetric(props) {
  return (
    <div>
      <dt>{props.label}</dt>
      <dd title={exactDuration(props.value)}>{duration(props.value)}</dd>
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
      <TokenMetric label="Tokens d’entrée" value={props.usage.input_tokens} segment={props.legend && 'input'} />
      <TokenMetric label="Tokens de sortie" value={props.usage.output_tokens} segment={props.legend && 'output'} />
      <TokenMetric label="Total de tokens" value={props.usage.total_tokens} />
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
        <DurationMetric label="Durée cumulée" value={props.duration} />
      </dl>
    </>
  );
}

function TokenShare(props) {
  const ratio = () => props.tokens != null && props.total > 0 ? props.tokens / props.total : undefined;
  return (
    <div class="token-share">
      <span>Part du total de tokens</span>
      <strong>{ratio() === undefined ? '—' : percent.format(ratio())}</strong>
      <div class="share-track" aria-hidden="true">
        <Show when={ratio() !== undefined}>
          <span class="share-fill" style={{ width: `${ratio() * 100}%` }} />
        </Show>
      </div>
    </div>
  );
}

export default function Metrics(props) {
  const elapsed = createMemo(() =>
    props.live ? Math.max(0, props.now - Date.parse(props.snapshot.generated_at)) / 1000 : 0
  );
  const agentKinds = createMemo(() => Object.keys(props.snapshot.metrics_by_agent ?? {}));

  return (
    <Show
      when={props.attempt}
      fallback={
        <>
          <section class="usage-panel usage-global" aria-labelledby="metrics-global">
            <h2 id="metrics-global">Métriques globales</h2>
            <Totals
              usage={props.snapshot.agent_totals}
              duration={props.snapshot.agent_totals.seconds_running + elapsed() * props.snapshot.running.length}
              label="Compteurs globaux"
            />
          </section>
          <Show when={agentKinds().length > 0}>
            <section aria-labelledby="metrics-by-agent">
              <h2 id="metrics-by-agent">Métriques par agent</h2>
              <div class="agent-breakdown">
                <For each={agentKinds()}>
                  {(kind) => {
                    const usage = () => props.snapshot.metrics_by_agent[kind];
                    const activeCount = createMemo(() => props.snapshot.running.filter((row) => row.agent_kind === kind).length);
                    return (
                      <Show when={usage()}>
                        {(current) => (
                          <div class="agent-metrics">
                            <div class="agent-metrics-heading">
                              <h3><AgentBadge kind={kind} /></h3>
                              <TokenShare tokens={current().total_tokens} total={props.snapshot.agent_totals.total_tokens} />
                            </div>
                            <Totals
                              usage={current()}
                              duration={current().seconds_running + elapsed() * activeCount()}
                              label={`Compteurs ${agents[kind] ?? kind}`}
                            />
                          </div>
                        )}
                      </Show>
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
          <dl class="attempt-metrics">
            <DurationMetric label="Durée de la tentative" value={attempt().seconds_running + elapsed()} />
            <Show when={attempt().tokens}>
              {(usage) => <Counters usage={usage()} />}
            </Show>
          </dl>
          <Show when={!attempt().tokens}>
            <p class="metadata">Aucun compteur de tokens reçu.</p>
          </Show>
        </>
      )}
    </Show>
  );
}
