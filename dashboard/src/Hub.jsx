import { For, Show } from 'solid-js';
import { catalogTotals, trackerContext } from './catalog.js';
import { countdown, duration, exactDuration, exactTokens, tokens } from './format.js';
import { agents } from './labels.js';

export { catalogTotals };

function ActivityLine(props) {
  const parts = () => (props.text || 'Aucune activité').split(/\b(GH-\d+)\b/);
  return (
    <p class="activity-line">
      <For each={parts()}>
        {(part, index) => index() % 2 ? <span class="ticket-id">{part}</span> : part}
      </For>
    </p>
  );
}

export default function Hub(props) {
  const totals = () => catalogTotals(props.catalog);
  const trackers = () => {
    const projects = props.catalog.workflows.filter((workflow) => workflow.tracker.startsWith('github_project:')).length;
    const issues = totals().loaded - projects;
    return [projects && `${projects} Projects v2`, issues && `${issues} Issues`].filter(Boolean).join(' · ');
  };
  const breakdown = (key) => props.catalog.workflows
    .filter((workflow) => workflow.counts[key])
    .map((workflow) => `${trackerContext(workflow.tracker).repository.split('/').pop()} (${workflow.counts[key]})`)
    .join(' · ');
  const elapsed = () => props.live ? Math.max(0, (props.now - props.receivedAt) / 1000) : 0;
  const seconds = () => totals().seconds + elapsed() * totals().running;
  const soonestRetry = () => {
    const times = props.catalog.workflows
      .map((workflow) => Date.parse(workflow.next_retry_at))
      .filter(Number.isFinite);
    return times.length ? Math.min(...times) : null;
  };
  const retryLead = () => {
    const at = soonestRetry();
    if (at == null) return breakdown('retrying');
    const remaining = (at - props.now) / 1000;
    return remaining > 0 ? `Prochaine dans ${duration(remaining)}` : 'Échéance atteinte';
  };
  const ciLead = () => {
    const ready = totals().ready;
    if (!ready) return '';
    const ok = props.catalog.workflows.reduce((sum, workflow) => sum + (workflow.ci_ok ?? 0), 0);
    return `CI verte sur ${ok}/${ready}`;
  };
  const failureLead = () => {
    const workflow = props.catalog.workflows.find((item) => item.failed_identifier);
    if (!workflow) return breakdown('failed');
    const repo = trackerContext(workflow.tracker).repository.split('/').pop();
    return `${workflow.failed_identifier} sur ${repo}`;
  };
  return (
    <div class="hub">
      <dl class="kpi-grid kpi-grid-6" aria-label="Synthèse de l’instance">
        <div class="kpi"><dt>Workflows actifs</dt><dd>{totals().active}</dd><dd class="kpi-sub">{trackers()}</dd></div>
        <div class="kpi" data-tone="info"><dt>Tentatives actives</dt><dd>{totals().running}</dd><dd class="kpi-sub">{breakdown('running')}</dd></div>
        <div class="kpi"><dt>Relances</dt><dd>{totals().retrying}</dd><dd class="kpi-sub">{retryLead()}</dd></div>
        <div class="kpi"><dt>PR prêtes</dt><dd>{totals().ready}</dd><dd class="kpi-sub">{ciLead()}</dd></div>
        <div class="kpi" data-tone="danger"><dt>Échecs définitifs</dt><dd>{totals().failed}</dd><dd class="kpi-sub">{failureLead()}</dd></div>
        <div class="kpi">
          <dt>Tokens instance</dt>
          <dd title={exactTokens(totals().tokens)}>{tokens(totals().tokens)}</dd>
          <dd class="kpi-sub" title={exactDuration(seconds())}>Durée cumulée : {duration(seconds())}</dd>
        </div>
      </dl>
      <section class="workflow-list panel" aria-labelledby="workflows">
        <header class="panel-heading">
          <h2 id="workflows">Workflows configurés <code>(/workflows/&lt;rang&gt;/)</code></h2>
          <span class="metadata">Sélectionnez un workflow pour ouvrir son tableau de bord en temps réel</span>
        </header>
        <For each={props.catalog.workflows}>
          {(workflow) => (
            <article class="workflow-card" data-active={workflow.counts.running > 0}>
              <header class="workflow-card-head">
                <div>
                  <p class="mono rank">#{workflow.rank}</p>
                  <strong>{trackerContext(workflow.tracker).repository}</strong>
                  <span class="tracker">{trackerContext(workflow.tracker).tracker}</span>
                  <p class="mono workflow-path">{workflow.workflow_path}</p>
                  <p class="agent-chain">
                    <For each={workflow.agents}>
                      {(kind) => <span class="badge" data-agent={kind}>{agents[kind] ?? kind}</span>}
                    </For>
                  </p>
                </div>
                <a class={workflow.counts.running > 0 ? 'button button-primary' : 'button'} href={workflow.prefix}>Ouvrir →</a>
              </header>
              <div class="workflow-summary">
                <ul class="count-pills">
                  <li data-tone={workflow.counts.running ? 'info' : undefined}>
                    {workflow.counts.running} active{workflow.counts.running > 1 ? 's' : ''}
                    <Show when={workflow.slots}> ({workflow.slots.used}/{workflow.slots.configured} slots)</Show>
                  </li>
                  <Show when={workflow.counts.retrying > 0}>
                    <li data-tone="warning">
                      {workflow.counts.retrying} relance{workflow.counts.retrying > 1 ? 's' : ''}
                      <Show when={Number.isFinite(Date.parse(workflow.next_retry_at))}>
                        {' '}({countdown((Date.parse(workflow.next_retry_at) - props.now) / 1000)})
                      </Show>
                    </li>
                  </Show>
                  <Show when={workflow.counts.ready > 0}>
                    <li data-tone="success">{workflow.counts.ready} PR prête{workflow.counts.ready > 1 ? 's' : ''}</li>
                  </Show>
                  <Show when={workflow.counts.failed > 0}>
                    <li data-tone="failure">{workflow.counts.failed} échec{workflow.counts.failed > 1 ? 's' : ''}</li>
                  </Show>
                  <Show when={!workflow.counts.retrying && !workflow.counts.ready && !workflow.counts.failed}>
                    <li>Aucun ticket en attente</li>
                  </Show>
                </ul>
                <ActivityLine text={workflow.activity} />
              </div>
            </article>
          )}
        </For>
      </section>
    </div>
  );
}
