import assert from 'node:assert/strict';
import test from 'node:test';
import { createServer } from 'vite';
import solid from 'vite-plugin-solid';
import { catalogTotals } from './catalog.js';

const catalog = {
  version: '0.0.5',
  draining: false,
  slots: { used: 1, configured: 4 },
  workflows: [
    {
      rank: 1,
      prefix: '/workflows/1/',
      tracker: 'github_project:monzey/3/monzey/meloetta',
      slots: { used: 1, configured: 2 },
      workflow_path: '/srv/WORKFLOW.md',
      agents: ['antigravity', 'codex', 'claude', 'grok'],
      counts: { running: 1, retrying: 2, ready: 3, failed: 0 },
      tokens: { total_tokens: 1200, seconds_running: 40 },
      next_retry_at: '2026-12-10T12:04:12Z',
      ci_ok: 2,
      activity: 'GH-9 $ cargo test · GH-12 > github_publish',
    },
    {
      rank: 2,
      prefix: '/workflows/2/',
      tracker: 'monzey/arceus',
      workflow_path: '/srv/other/WORKFLOW.md',
      agents: ['codex'],
      counts: { running: 0, retrying: 0, ready: 1, failed: 4 },
      tokens: { total_tokens: 30, seconds_running: 5 },
      ci_ok: 1,
      failed_identifier: 'GH-96',
      activity: null,
    },
  ],
};

test('sums the instance catalog without counting retryable failures as definitive', () => {
  assert.deepEqual(catalogTotals(catalog), {
    loaded: 2,
    active: 1,
    running: 1,
    retrying: 2,
    ready: 4,
    failed: 4,
    tokens: 1230,
    seconds: 45,
  });
});

test('renders the workflow selector', async () => {
  const server = await createServer({
    configFile: false,
    plugins: [solid({ ssr: true })],
    server: { middlewareMode: true, ws: false },
  });
  try {
    const { default: Hub } = await server.ssrLoadModule('/src/Hub.jsx');
    const { createComponent, renderToString } = await server.ssrLoadModule('solid-js/web');
    const html = renderToString(() => createComponent(Hub, {
      catalog,
      now: Date.parse('2026-12-10T12:00:01Z'),
      receivedAt: Date.parse('2026-12-10T12:00:00Z'),
      live: true,
    })).replaceAll(/<!--.*?-->/g, '');
    assert.match(html, /data-active="true".*monzey\/meloetta.*github_project #3.*1 active.*1\/2 slots/s);
    assert.match(html, /Workflows actifs<\/dt><dd>1/);
    assert.match(html, /1 Projects v2 · 1 Issues/);
    assert.match(html, /Tentatives actives<\/dt><dd>1/);
    assert.match(html, /Échecs définitifs<\/dt><dd>4/);
    assert.match(html, /data-agent="claude">Claude/);
    assert.match(html, /data-agent="grok">Grok/);
    assert.match(html, /href="\/workflows\/1\/".*Ouvrir →/s);
    assert.match(html, /class="ticket-id">GH-9<\/span> \$ cargo test/);
    assert.match(html, /Prochaine dans 4m 11s/);
    assert.match(html, /CI verte sur 3\/4/);
    assert.match(html, /GH-96 sur arceus/);
    assert.match(html, /2 relances \(T-04:11\)/);
    assert.match(html, /class="ticket-id">GH-12<\/span>/);
    assert.match(html, /class="button" href="\/workflows\/2\/"/);
    assert.match(html, /monzey\/arceus/);
  } finally {
    await server.close();
  }
});
