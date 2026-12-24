import assert from 'node:assert/strict';
import test from 'node:test';
import { createServer } from 'vite';
import solid from 'vite-plugin-solid';

test('renders global, per-agent and active metrics with live durations', async () => {
  const server = await createServer({
    configFile: false,
    plugins: [solid({ ssr: true })],
    server: { middlewareMode: true, ws: false },
  });
  try {
    const { default: Metrics } = await server.ssrLoadModule('/src/Metrics.jsx');
    const { createComponent, renderToString } = await server.ssrLoadModule('solid-js/web');
    const generated_at = '2026-12-10T12:00:00Z';
    const attempt = {
      agent_kind: 'antigravity', seconds_running: 3,
      tokens: { input_tokens: 17, output_tokens: 0, total_tokens: null },
    };
    const snapshot = {
      generated_at,
      running: [attempt],
      agent_totals: { input_tokens: 29, output_tokens: 3, total_tokens: 15, seconds_running: 5 },
      metrics_by_agent: {
        codex: { input_tokens: 12, output_tokens: 3, total_tokens: 15, seconds_running: 2 },
        antigravity: { input_tokens: 17, output_tokens: 0, total_tokens: 0, seconds_running: 3 },
      },
    };
    const props = { snapshot, now: Date.parse(generated_at) + 1000, live: true };
    const totals = renderToString(() => createComponent(Metrics, props));
    assert.match(totals, /Tokens cumulés.*>15<.*>29<.*>3<.*>6s</s);
    assert.match(totals, /class="mobile-agents">· 2 agents</);
    assert.match(totals, /class="token-input" style="width:90.625%/);
    assert.match(totals, /Part du total de tokens.*class="share-fill" style="width:100%/s);
    assert.match(totals, /Antigravity.*Part du total de tokens.*class="share-fill" style="width:0%/s);
    assert.match(totals, /Agents.*Codex.*>15<.*>12<.*>3<.*>2s</s);
    assert.match(totals, /Antigravity.*>0<.*>17<.*>0<.*>4s</s);

    const active = renderToString(() => createComponent(Metrics, { ...props, attempt }));
    assert.match(active, /Durée de la tentative.*title="4 s">4s<.*>17<.*>0<.*>—</s);
    const compact = renderToString(() => createComponent(Metrics, {
      ...props, attempt: {
        ...attempt, seconds_running: 3842, tokens: { input_tokens: 12393, output_tokens: 0, total_tokens: 1248930 },
      }, live: false,
    }));
    assert.match(compact, /title="3\u202f842 s">1h 04m/);
    assert.match(compact, /title="12\u202f393">12,4 k/);
    assert.match(compact, /title="1\u202f248\u202f930">1,25 M/);
    const noUsage = renderToString(() => createComponent(Metrics, {
      ...props, attempt: { ...attempt, tokens: null }, live: false,
    }));
    assert.match(noUsage, /Durée de la tentative.*>3s<.*Aucun compteur de tokens reçu/s);

    const idleTotals = renderToString(() => createComponent(Metrics, {
      ...props,
      snapshot: {
        ...snapshot, running: [], metrics_by_agent: {},
        agent_totals: { input_tokens: 0, output_tokens: 0, total_tokens: 0, seconds_running: 5 },
      },
      live: false,
    }));
    assert.match(idleTotals, /Tokens cumulés.*>5s</s);
    assert.doesNotMatch(idleTotals, />Agents</);
    assert.doesNotMatch(idleTotals, /class="token-input"|class="token-output"/);
  } finally {
    await server.close();
  }
});

async function assertAgentMetrics(kind, label) {
  const server = await createServer({
    configFile: false,
    plugins: [solid({ ssr: true })],
    server: { middlewareMode: true, ws: false },
  });
  try {
    const { SnapshotView } = await server.ssrLoadModule('/src/App.jsx');
    const { createComponent, renderToString } = await server.ssrLoadModule('solid-js/web');
    const generated_at = '2026-12-10T12:00:00Z';
    const stamp = { event: 'agent_activity', at: generated_at, reason: null };
    const snapshot = {
      generated_at,
      counts: { running: 1, retrying: 1 },
      running: [
        {
          issue_id: '43',
          issue_identifier: 'GH-43',
          issue_url: 'https://github.com/monzey/meloetta/issues/43',
          last_event: stamp,
          last_result: null,
          review: null,
          agent_kind: kind,
          resumed_from: 'antigravity',
          resume_reason: 'agent_quota_exhausted',
          quota_retry_at: '2026-12-10T13:00:00Z',
          attempt: 2,
          turn_count: 1,
          started_at: generated_at,
          seconds_running: 4,
          tokens: { input_tokens: 100, output_tokens: 7, total_tokens: 107 },
          phase: 'running',
        },
      ],
      retrying: [
        {
          issue_id: '44',
          issue_identifier: 'GH-44',
          issue_url: null,
          last_event: { event: 'retry_scheduled', at: generated_at, reason: `${kind}_turn_timeout` },
          last_result: null,
          review: null,
          attempt: 1,
          due_at: '2026-12-10T12:01:00Z',
          delay_ms: 60000,
          reason: `${kind}_turn_timeout`,
          agent_kind: kind,
        },
      ],
      issues: [
        {
          issue_id: '45',
          issue_identifier: 'GH-45',
          issue_url: null,
          last_event: { event: 'failed', at: generated_at, reason: `${kind}_permission_denied` },
          last_result: { event: 'failed', at: generated_at, reason: `${kind}_authentication_required` },
          review: null,
        },
        {
          issue_id: '46',
          issue_identifier: 'GH-46',
          last_event: { event: 'review_ready', at: generated_at },
          last_result: { event: 'review_ready', at: generated_at },
        },
        {
          issue_id: '47',
          issue_identifier: 'GH-47',
          last_event: { event: 'retry_scheduled', at: generated_at },
          last_result: { event: 'retryable_failure', at: generated_at },
        },
      ],
      agent_totals: { input_tokens: 100, output_tokens: 7, total_tokens: 107, seconds_running: 4 },
      metrics_by_agent: {
        [kind]: { input_tokens: 100, output_tokens: 7, total_tokens: 107, seconds_running: 4 },
      },
    };
    const html = renderToString(() => createComponent(SnapshotView, {
      snapshot,
      now: Date.parse(generated_at) + 1000,
      live: true,
    })).replaceAll(/<!--.*?-->/g, '');
    assert.match(html, new RegExp(`Agents.*${label}.*aria-label="Compteurs ${label}".*>107<.*>100<.*>7<.*>5s<`, 's'));
    assert.match(html, /Synthèse des tickets.*Actives.*kpi-value">1.*Relances.*kpi-value">1.*PR prêtes.*kpi-value">1.*Échecs.*kpi-value">2/s);
    assert.match(html, new RegExp(`En cours d’exécution.*GH-43.*${label}.*EN COURS.*1 tour`, "s"));
    assert.match(html, /title="59 s">T-00:59/);
    assert.match(html, /Antigravity.*Quota épuisé/s);
    assert.match(html, new RegExp(`Relances.*GH-44.*${label}.*Délai de la tentative ${label} dépassé`, 's'));
    assert.ok(html.includes(`Authentification ${label} requise`));
    assert.ok(html.includes(`Action refusée par ${label}`));
    assert.match(html, /class="telemetry-drawer".*hidden.*Workspaces isolés/s);
  } finally {
    await server.close();
  }
}

for (const [kind, label] of [['grok', 'Grok'], ['claude', 'Claude']]) {
  test(`renders ${label} in attempts, retries, failovers, reasons and metrics`, () => assertAgentMetrics(kind, label));
}
