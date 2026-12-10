import assert from 'node:assert/strict';
import test from 'node:test';
import { createServer } from 'vite';

test('renders global, per-agent and active metrics with live durations', async () => {
  const server = await createServer({ server: { middlewareMode: true, ws: false } });
  try {
    const { default: Metrics } = await server.ssrLoadModule('/src/Metrics.svelte');
    const { render } = await server.ssrLoadModule('svelte/server');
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
    const { body: totals } = render(Metrics, { props });
    assert.match(totals, /Métriques globales.*>29<.*>3<.*>15<.*>6 s</s);
    assert.match(totals, /Métriques par agent.*Codex.*>12<.*>3<.*>15<.*>2 s</s);
    assert.match(totals, /Antigravity.*>17<.*>0<.*>0<.*>4 s</s);

    const { body: active } = render(Metrics, { props: { ...props, attempt } });
    assert.match(active, /Durée de la tentative.*>4 s<.*>17<.*>0<.*>—</s);
    const { body: noUsage } = render(Metrics, {
      props: { ...props, attempt: { ...attempt, tokens: null }, live: false },
    });
    assert.match(noUsage, /Durée de la tentative.*>3 s<.*Aucun compteur de tokens reçu/s);
  } finally {
    await server.close();
  }
});
