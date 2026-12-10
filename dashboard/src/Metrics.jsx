import { For, Show, createMemo } from 'solid-js';

const number = new Intl.NumberFormat('fr');
const agents = { codex: 'Codex', antigravity: 'Antigravity', grok: 'Grok' };

function seconds(value) {
  return `${number.format(Math.max(0, Math.floor(value)))} s`;
}

function tokens(value) {
  return value == null ? '—' : number.format(value);
}

function Counters(props) {
  return (
    <>
      <div><dt>Tokens d’entrée</dt><dd>{tokens(props.usage.input_tokens)}</dd></div>
      <div><dt>Tokens de sortie</dt><dd>{tokens(props.usage.output_tokens)}</dd></div>
      <div><dt>Total de tokens</dt><dd>{tokens(props.usage.total_tokens)}</dd></div>
    </>
  );
}

function Totals(props) {
  return (
    <dl class="metrics" aria-label={props.label}>
      <Counters usage={props.usage} />
      <div><dt>Durée cumulée</dt><dd>{seconds(props.duration)}</dd></div>
    </dl>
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
          <Totals
            usage={props.snapshot.agent_totals}
            duration={props.snapshot.agent_totals.seconds_running + elapsed() * props.snapshot.running.length}
            label="Métriques globales"
          />
          <Show when={agentKinds().length > 0}>
            <section aria-labelledby="metrics-by-agent">
              <h2 id="metrics-by-agent">Métriques par agent</h2>
              <For each={agentKinds()}>
                {(kind) => {
                  const name = agents[kind] ?? kind;
                  const usage = () => props.snapshot.metrics_by_agent[kind];
                  const activeCount = () => props.snapshot.running.filter((row) => row.agent_kind === kind).length;
                  return (
                    <Show when={usage()}>
                      {(current) => (
                        <>
                          <h3>{name}</h3>
                          <Totals
                            usage={current()}
                            duration={current().seconds_running + elapsed() * activeCount()}
                            label={name}
                          />
                        </>
                      )}
                    </Show>
                  );
                }}
              </For>
            </section>
          </Show>
        </>
      }
    >
      {(attempt) => (
        <>
          <dl class="attempt-metrics">
            <div><dt>Durée de la tentative</dt><dd>{seconds(attempt().seconds_running + elapsed())}</dd></div>
            <Show when={attempt().tokens}>
              {(usage) => <Counters usage={usage()} />}
            </Show>
          </dl>
          <Show when={!attempt().tokens}>
            <p>Aucun compteur de tokens reçu.</p>
          </Show>
        </>
      )}
    </Show>
  );
}
