import assert from 'node:assert/strict';
import test from 'node:test';
import { createServer } from 'vite';
import solid from 'vite-plugin-solid';

async function withSsr(run) {
  const server = await createServer({
    configFile: false,
    plugins: [solid({ ssr: true })],
    server: { middlewareMode: true, ws: false },
  });
  try {
    return await run(server);
  } finally {
    await server.close();
  }
}

test('renders ticket titles across all sections and live current_activity on active cards', async () => {
  await withSsr(async (server) => {
    const { SnapshotView } = await server.ssrLoadModule('/src/App.jsx');
    const { createComponent, renderToString } = await server.ssrLoadModule('solid-js/web');
    const generated_at = '2026-12-10T12:00:00Z';
    const stamp = { event: 'agent_activity', at: generated_at, reason: null };
    const snapshot = {
      generated_at,
      counts: { running: 1, retrying: 1 },
      running: [
        {
          issue_id: '40',
          issue_identifier: 'GH-40',
          issue_title: 'Afficher le fil d’activité en direct',
          issue_url: 'https://github.com/monzey/meloetta/issues/40',
          last_event: stamp,
          last_result: null,
          review: null,
          current_activity: {
            kind: 'command',
            summary: 'cargo test --locked',
            status: 'running',
            at: generated_at,
          },
          agent_kind: 'codex',
          resumed_from: null,
          resume_reason: null,
          quota_retry_at: null,
          attempt: 1,
          turn_count: 1,
          started_at: generated_at,
          seconds_running: 12,
          tokens: { input_tokens: 50, output_tokens: 10, total_tokens: 60 },
          phase: 'running',
        },
      ],
      retrying: [
        {
          issue_id: '41',
          issue_identifier: 'GH-41',
          issue_title: 'Corriger la relance CI',
          issue_url: null,
          last_event: { event: 'retry_scheduled', at: generated_at, reason: 'ci_waiting' },
          last_result: null,
          review: null,
          current_activity: null,
          attempt: 1,
          due_at: '2026-12-10T12:01:00Z',
          delay_ms: 60000,
          reason: 'ci_waiting',
          agent_kind: 'antigravity',
        },
      ],
      issues: [
        {
          issue_id: '42',
          issue_identifier: 'GH-42',
          issue_title: 'Nettoyer la copie terminée',
          issue_url: null,
          last_event: { event: 'completed', at: generated_at, reason: null },
          last_result: { event: 'completed', at: generated_at, reason: null },
          review: null,
          current_activity: null,
        },
      ],
      agent_totals: { input_tokens: 50, output_tokens: 10, total_tokens: 60, seconds_running: 12 },
      metrics_by_agent: {
        codex: { input_tokens: 50, output_tokens: 10, total_tokens: 60, seconds_running: 12 },
      },
    };

    const html = renderToString(() => createComponent(SnapshotView, {
      snapshot,
      now: Date.parse(generated_at) + 1000,
      live: true,
      selected: 'GH-40',
    }));

    assert.match(html, /GH-40.*Afficher le fil d’activité en direct/s);
    assert.match(html, /Commande.*cargo test --locked.*En cours/s);
    assert.match(html, /GH-41.*Corriger la relance CI/s);
    assert.match(html, /GH-42.*Nettoyer la copie terminée/s);
    assert.match(html, /aria-expanded="true".*Détails/s);
  });
});

test('renders TicketDetail with timeline, turn summary, PR/CI and Git overview, plus absent Git fallback', async () => {
  await withSsr(async (server) => {
    const { default: TicketDetail } = await server.ssrLoadModule('/src/TicketDetail.jsx');
    const { createComponent, renderToString } = await server.ssrLoadModule('solid-js/web');
    const at = '2026-12-10T12:00:00Z';
    const detail = {
      issue_id: '40',
      issue_identifier: 'GH-40',
      issue_title: 'Fil d’activité et détail Git',
      issue_url: 'https://github.com/monzey/meloetta/issues/40',
      last_event: { event: 'agent_activity', at, reason: null },
      last_result: { event: 'published', at, reason: null },
      review: {
        pull_url: 'https://github.com/monzey/meloetta/pull/50',
        commit: '0123456789abcdef0123456789abcdef01234567',
        awaiting_review: true,
        ci: {
          status: 'success',
          observed_at: at,
          run_url: 'https://github.com/monzey/meloetta/actions/runs/99',
        },
      },
      current_activity: {
        kind: 'tool',
        summary: 'github_publish',
        status: 'completed',
        at,
      },
      running: {
        issue_id: '40',
        issue_identifier: 'GH-40',
        agent_kind: 'antigravity',
        resumed_from: 'codex',
        resume_reason: 'agent_quota_exhausted',
        quota_retry_at: '2026-12-10T13:00:00Z',
        attempt: 2,
        turn_count: 1,
        started_at: at,
        seconds_running: 8,
        tokens: { input_tokens: 120, output_tokens: 30, total_tokens: 150 },
        phase: 'running',
      },
      retry: null,
      last_turn_summary: 'Implémentation terminée.\nTous les tests passent.',
      activity: [
        { kind: 'lifecycle', summary: 'Tentative lancée (Antigravity)', status: 'running', at },
        { kind: 'file', summary: 'src/dashboard.rs', status: 'completed', at },
        { kind: 'tool', summary: 'github_publish', status: 'completed', at },
      ],
      git: {
        branch: 'meloetta/GH-40',
        head_sha: '0123456789abcdef0123456789abcdef01234567',
        head_short_sha: '0123456',
        base_ref: 'origin/main',
        commits_ahead: [
          { sha: '0123456', subject: 'feat(dashboard): live activity feed' },
        ],
        commits_ahead_total: 25,
        files: [
          { path: 'src/dashboard.rs', status: 'modified', additions: 42, deletions: 8 },
          { path: 'dashboard/src/TicketDetail.jsx', status: 'untracked', additions: null, deletions: null },
        ],
        files_total: 52,
        dirty: true,
      },
    };

function plainHtml(html) {
  return html.replaceAll(/<!--.*?-->/g, '');
}

    const fullHtml = plainHtml(renderToString(() => createComponent(TicketDetail, {
      identifier: 'GH-40',
      detail,
      status: 'ready',
      snapshot: { generated_at: at, running: [detail.running] },
      now: Date.parse(at) + 1000,
      live: true,
    })));

    assert.match(fullHtml, /GH-40.*Fil d’activité et détail Git/s);
    assert.match(fullHtml, /Ticket GitHub.*Pull Request.*Run GitHub Actions/s);
    assert.match(fullHtml, /CI réussie/);
    assert.match(fullHtml, /Implémentation terminée\.\nTous les tests passent\./);
    assert.match(fullHtml, /meloetta\/GH-40/);
    assert.match(fullHtml, /0123456.*feat\(dashboard\): live activity feed/s);
    assert.match(fullHtml, /Affichage des 1 commits les plus récents sur 25/);
    assert.match(fullHtml, /Modifié.*src\/dashboard\.rs.*\+42 \/ -8/s);
    assert.match(fullHtml, /Non suivi.*dashboard\/src\/TicketDetail\.jsx/s);
    assert.match(fullHtml, /Affichage de 2 fichiers sur 52/);
    // Reverse-chronological order: latest step (github_publish) rendered before earlier step
    const toolIndex = fullHtml.indexOf('github_publish');
    const launchIndex = fullHtml.indexOf('Tentative lancée (Antigravity)');
    assert.ok(toolIndex !== -1 && launchIndex !== -1 && toolIndex < launchIndex);

    // Absent Git copy, detached/empty states
    const emptyHtml = plainHtml(renderToString(() => createComponent(TicketDetail, {
      identifier: 'GH-40',
      detail: {
        ...detail,
        running: null,
        retry: {
          attempt: 2,
          due_at: '2026-12-10T12:02:00Z',
          delay_ms: 120000,
          reason: 'pr_merge_conflict',
          agent_kind: 'codex',
        },
        last_turn_summary: null,
        activity: [],
        git: null,
      },
      status: 'ready',
      snapshot: null,
      now: Date.parse(at),
      live: false,
    })));

    assert.match(emptyHtml, /Copie de travail indisponible/);
    assert.match(emptyHtml, /Aucun compte rendu de fin de tour enregistré/);
    assert.match(emptyHtml, /Aucune activité enregistrée/);
    assert.match(emptyHtml, /Relance \(tentative 2\) · Conflit de fusion avec la branche de base/);
  });
});
