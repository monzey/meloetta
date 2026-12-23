import { For, Show } from 'solid-js';
import { catalogTotals } from './catalog.js';
import { duration, exactDuration, exactTokens, tokens } from './format.js';
import { agents } from './labels.js';

export { catalogTotals };

function ActivityLine(props) {
  const text = () => props.text ?? '';
  const identifier = () => text().match(/^(GH-\d+)/)?.[1];
  return (
    <p class="activity-line">
      <Show when={identifier()} fallback={text() || 'Aucune activité'}>
        {(id) => (
          <>
            <span class="ticket-id">{id()}</span>
            {text().slice(id().length)}
          </>
        )}
      </Show>
    </p>
  );
}

export default function Hub(props) {
  const totals = () => catalogTotals(props.catalog);
  const elapsed = () => props.live ? Math.max(0, (props.now - props.receivedAt) / 1000) : 0;
  const seconds = () => totals().seconds + elapsed() * totals().running;
  return (
    <div class="hub">
      <dl class="kpi-grid kpi-grid-6" aria-label="Synthèse de l’instance">
        <div class="kpi"><dt>Workflows actifs</dt><dd>{totals().active}</dd></div>
        <div class="kpi" data-tone="info"><dt>Tentatives actives</dt><dd>{totals().running}</dd></div>
        <div class="kpi"><dt>Relances</dt><dd>{totals().retrying}</dd></div>
        <div class="kpi"><dt>PR prêtes</dt><dd>{totals().ready}</dd></div>
        <div class="kpi" data-tone="danger"><dt>Échecs définitifs</dt><dd>{totals().failed}</dd></div>
        <div class="kpi">
          <dt>Tokens instance</dt>
          <dd title={exactTokens(totals().tokens)}>{tokens(totals().tokens)}</dd>
          <p class="kpi-sub" title={exactDuration(seconds())}>{duration(seconds())}</p>
        </div>
      </dl>
      <div class="workflow-list">
        <For each={props.catalog.workflows}>
          {(workflow) => (
            <article class="panel workflow-card">
              <header class="workflow-card-head">
                <div>
                  <p class="mono ticket-id">#{workflow.rank}</p>
                  <h2>{workflow.tracker}</h2>
                  <p class="mono workflow-path">{workflow.workflow_path}</p>
                  <p class="agent-chain">
                    <For each={workflow.agents}>
                      {(kind) => <span class="badge" data-agent={kind}>{agents[kind] ?? kind}</span>}
                    </For>
                  </p>
                </div>
                <a class="button button-primary" href={workflow.prefix}>Ouvrir →</a>
              </header>
              <ul class="count-pills">
                <li data-tone="info">{workflow.counts.running} actives</li>
                <li data-tone="warning">{workflow.counts.retrying} relances</li>
                <li data-tone="success">{workflow.counts.ready} PR prêtes</li>
                <li data-tone="failure">{workflow.counts.failed} échecs</li>
              </ul>
              <ActivityLine text={workflow.activity} />
            </article>
          )}
        </For>
      </div>
    </div>
  );
}
