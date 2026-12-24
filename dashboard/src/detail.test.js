import assert from 'node:assert/strict';
import test from 'node:test';
import { createServer } from 'vite';
import solid from 'vite-plugin-solid';

function plainHtml(html) {
  return html.replaceAll(/<!--.*?-->/g, '');
}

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
          phase: 'handing_off',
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
        { issue_identifier: 'GH-43', last_result: { event: 'local_handoff', at: generated_at } },
        { issue_identifier: 'GH-44', last_result: { event: 'review_ready', at: generated_at }, review: { ci: { status: 'success' } } },
        {
          issue_id: '42',
          last_attempt: { agent_kind: 'grok', seconds_running: 65 },
          issue_identifier: 'GH-42',
          issue_title: 'Nettoyer la copie terminée',
          issue_url: null,
          last_event: { event: 'completed', at: generated_at, reason: null },
          last_result: { event: 'completed', at: generated_at, reason: null },
          review: {
            pull_url: 'https://github.com/monzey/meloetta/pull/42',
            ci: {
              status: 'failed',
              observed_at: generated_at,
              run_url: 'https://github.com/monzey/meloetta/actions/runs/42',
            },
          },
          current_activity: null,
        },
      ],
      agent_totals: { input_tokens: 50, output_tokens: 10, total_tokens: 60, seconds_running: 12 },
      metrics_by_agent: {
        codex: { input_tokens: 50, output_tokens: 10, total_tokens: 60, seconds_running: 12 },
      },
    };

    const html = plainHtml(renderToString(() => createComponent(SnapshotView, {
      snapshot,
      now: Date.parse(generated_at) + 1000,
      live: true,
      selected: 'GH-40',
    })));

    assert.match(html, /GH-40.*Afficher le fil d’activité en direct/s);
    assert.match(html, /class="cmd-text">\$ cargo test --locked/);
    assert.match(html, /data-agent="codex">Codex<.*1 tour/s);
    assert.match(html, /class="issue-right-meta".*13s/s);
    assert.match(html, /data-tone="accent">REMISE EN REVUE</);
    assert.match(html, /GH-41.*Corriger la relance CI/s);
    assert.match(html, /GH-43.*data-tone="accent">COPIE REMISE/s);
    assert.match(html, /GH-44.*data-tone="success">PR PRÊTE · CI OK/s);
    assert.match(html, /GH-42.*Nettoyer la copie terminée/s);
    assert.match(html, /GH-42.*Grok.*data-tone="failure">CI ÉCHEC<.*1m 05s/s);
    assert.doesNotMatch(html, /href="https:\/\/github.com\/monzey\/meloetta\/actions\/runs\/42"/);
    assert.match(html, /data-selected="true".*GH-40/s);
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
      last_result: { event: 'review_ready', at, reason: null },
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
        max_turns: 5,
        session_id: 'agy-7f2c9a1b',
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
          { path: 'README.md', status: 'modified', additions: null, deletions: 1 },
          { path: 'empty.txt', status: 'modified', additions: 0, deletions: 0 },
        ],
        files_total: 52,
        dirty: true,
      },
    };

    const fullHtml = plainHtml(renderToString(() => createComponent(TicketDetail, {
      identifier: 'GH-40',
      detail,
      status: 'ready',
      snapshot: { generated_at: at, running: [detail.running] },
      now: Date.parse(at) + 1000,
      live: true,
    })));

    assert.match(fullHtml, /Tentative 2 · Tour 1\/5.*session · agy-7f2c9a1b/s);
    assert.match(fullHtml, /GH-40.*Fil d’activité et détail Git/s);
    assert.match(fullHtml, /Issue #40 ↗.*PR #50 ↗.*CI réussie ↗/s);
    assert.match(fullHtml, /data-tone="success">CI OK/);
    assert.match(fullHtml, /data-tone="success">PR PRÊTE/);
    assert.match(fullHtml, /aria-label="Activité courante" role="group".*github_publish/s);
    assert.match(fullHtml, /Implémentation terminée\.\nTous les tests passent\./);
    assert.match(fullHtml, /meloetta\/GH-40/);
    assert.match(fullHtml, /0123456.*feat\(dashboard\): live activity feed/s);
    assert.match(fullHtml, /Affichage du commit le plus récent sur 25/);
    assert.match(fullHtml, /MODIFIÉ.*src\/dashboard\.rs.*class="git-add">\+42<\/span><span class="git-del">-8</s);
    assert.match(fullHtml, /class="git-additions" style="width:84%/);
    assert.match(fullHtml, /class="git-additions" style="width:0%/);
    assert.match(fullHtml, /README.md.*class="git-add">\+0<\/span><span class="git-del">-1</s);
    assert.match(fullHtml, /empty\.txt<\/code><span\b[^>]*class="git-stat"><span class="split-bar git-bar" aria-hidden="true"><\/span><span class="git-add">\+0<\/span><span class="git-del">-0<\/span><\/span>/);
    assert.match(fullHtml, /NON SUIVI.*dashboard\/src\/TicketDetail\.jsx/s);
    assert.match(fullHtml, /Affichage de 4 fichiers sur 52/);
    // Reverse-chronological order: latest step (github_publish) rendered before earlier step
    const toolIndex = fullHtml.indexOf('github_publish');
    const launchIndex = fullHtml.indexOf('Tentative lancée (Antigravity)');
    assert.ok(toolIndex !== -1 && launchIndex !== -1 && toolIndex < launchIndex);

    const history = Array.from({ length: 7 }, (_, index) => ({
      kind: 'command', summary: `commande-${index}`, status: 'completed', at,
    }));
    const preview = plainHtml(renderToString(() => createComponent(TicketDetail, {
      identifier: 'GH-40', detail: { ...detail, activity: history }, status: 'ready',
      snapshot: { generated_at: at, running: [detail.running] }, now: Date.parse(at),
    })));
    assert.match(preview, /7 \/ 50.*commande-6.*commande-1.*Afficher tout/s);
    assert.doesNotMatch(preview, /commande-0/);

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
      now: Date.parse(at) + 500,
      live: false,
    })));

    assert.match(emptyHtml, /Copie de travail indisponible/);
    assert.match(emptyHtml, /Aucun compte rendu de fin de tour enregistré/);
    assert.match(emptyHtml, /Aucune activité enregistrée/);
    assert.match(emptyHtml, /Relance \(tentative 2\).*Conflit de fusion avec la branche de base/s);
    assert.match(emptyHtml, /title="119,5 s">T-02:00/);

    // Overdue retry keeps exact due date visible
    const overdueHtml = plainHtml(renderToString(() => createComponent(TicketDetail, {
      identifier: 'GH-40',
      detail: {
        ...detail,
        running: null,
        retry: {
          attempt: 3,
          due_at: '2026-12-10T11:59:00Z',
          delay_ms: 0,
          reason: 'ci_waiting',
          agent_kind: 'codex',
        },
        git: null,
      },
      status: 'ready',
      snapshot: null,
      now: Date.parse(at),
      live: false,
    })));
    assert.match(overdueHtml, /title="0 s">Échéance atteinte<\/strong><time\b[^>]*datetime="2026-12-10T11:59:00Z"/);
  });
});

test('shows the Relancer button only for retryable states and renders clear feedback', async () => {
  await withSsr(async (server) => {
    const {
      default: TicketDetail,
      createRetryController,
      isRetryable,
    } = await server.ssrLoadModule('/src/TicketDetail.jsx');
    const { createComponent, renderToString } = await server.ssrLoadModule('solid-js/web');
    const at = '2026-12-11T14:00:00Z';
    const baseDetail = {
      issue_id: '69',
      issue_identifier: 'GH-69',
      issue_title: 'Relancer un ticket bloqué',
      issue_url: 'https://github.com/monzey/meloetta/issues/69',
      last_event: { event: 'failed', at, reason: 'antigravity_permission_denied' },
      last_result: { event: 'failed', at, reason: 'antigravity_permission_denied' },
      review: null,
      current_activity: null,
      running: null,
      retry: null,
      last_turn_summary: null,
      activity: [],
      git: null,
    };

    const renderDetail = (detail, retryState = { identifier: null, status: 'idle', message: null }) =>
      plainHtml(renderToString(() => createComponent(TicketDetail, {
        identifier: detail.issue_identifier,
        detail,
        status: 'ready',
        snapshot: null,
        now: Date.parse(at),
        live: true,
        retryState,
      })));

    const diagnosticHtml = renderDetail({
      ...baseDetail,
      last_error: 'Action refusée <outil> [REDACTED]',
    });
    assert.match(diagnosticHtml, /Détail de l’erreur/);
    assert.match(diagnosticHtml, /Action refusée &lt;outil(?:>|&gt;) \[REDACTED\]/);
    assert.doesNotMatch(renderDetail({ ...baseDetail, last_error: null }), /Détail de l’erreur/);

    // Retryable states: permanent failure, scheduled retry, local handoff
    const failedHtml = renderDetail({ ...baseDetail, retryable: true });
    assert.match(failedHtml, /<button[^>]*class="btn retry-button btn-danger-ghost"[^>]*>Relancer<\/button>/);

    const retryingHtml = renderDetail({
      ...baseDetail,
      retryable: true,
      last_result: { event: 'retryable_failure', at, reason: 'agent_turn_failed' },
      retry: { attempt: 2, due_at: '2026-12-11T14:05:00Z', delay_ms: 300000, reason: 'agent_turn_failed', agent_kind: 'codex' },
    });
    assert.match(retryingHtml, /<button[^>]*class="btn retry-button btn-danger-ghost"[^>]*>Relancer<\/button>/);

    const localHandoffHtml = renderDetail({
      ...baseDetail,
      retryable: true,
      last_event: { event: 'local_handoff', at, reason: null },
      last_result: { event: 'local_handoff', at, reason: null },
    });
    assert.match(localHandoffHtml, /<button[^>]*class="btn retry-button btn-danger-ghost"[^>]*>Relancer<\/button>/);

    // Non-retryable states: running, review_ready, published, withdrawn
    const runningHtml = renderDetail({
      ...baseDetail,
      retryable: false,
      running: {
        issue_id: '69',
        issue_identifier: 'GH-69',
        agent_kind: 'codex',
        attempt: 1,
        turn_count: 1,
        started_at: at,
        seconds_running: 4,
        phase: 'running',
      },
    });
    assert.doesNotMatch(runningHtml, /class="btn retry-button btn-danger-ghost"/);

    for (const event of ['review_ready', 'published', 'withdrawn']) {
      const nonRetryable = {
        ...baseDetail,
        retryable: false,
        last_event: { event, at, reason: null },
        last_result: { event, at, reason: null },
      };
      assert.equal(isRetryable(nonRetryable), false);
      assert.doesNotMatch(renderDetail(nonRetryable), /class="btn retry-button btn-danger-ghost"/);
    }

    // Feedback states: submitting, success (kept visible even after transitioning to running), error
    const submittingHtml = renderDetail(
      { ...baseDetail, retryable: true },
      { identifier: 'GH-69', status: 'submitting', message: 'Relance en cours…' },
    );
    assert.match(submittingHtml, /<button[^>]*class="btn retry-button btn-danger-ghost"[^>]*disabled[^>]*aria-busy="true"[^>]*>Relance en cours…<\/button>/);
    assert.match(submittingHtml, /class="retry-feedback"[^>]*data-tone="info"[^>]*role="status"[^>]*>Relance en cours…</);

    const successWhileRunningHtml = renderDetail(
      {
        ...baseDetail,
        retryable: false,
        running: {
          issue_id: '69',
          issue_identifier: 'GH-69',
          agent_kind: 'codex',
          attempt: 2,
          turn_count: 1,
          started_at: at,
          seconds_running: 1,
          phase: 'running',
        },
      },
      { identifier: 'GH-69', status: 'success', message: 'Relance demandée. Vérification au prochain cycle.' },
    );
    assert.doesNotMatch(successWhileRunningHtml, /class="btn retry-button btn-danger-ghost"/);
    assert.match(successWhileRunningHtml, /class="retry-feedback"[^>]*data-tone="success"[^>]*role="status"[^>]*>Relance demandée\. Vérification au prochain cycle\.</);

    const errorHtml = renderDetail(
      { ...baseDetail, retryable: true },
      { identifier: 'GH-69', status: 'error', message: 'Une tentative est déjà en cours pour ce ticket.' },
    );
    assert.match(errorHtml, /class="retry-feedback"[^>]*data-tone="failure"[^>]*role="alert"[^>]*>Une tentative est déjà en cours pour ce ticket\.</);

    // Interactive controller: prevents double submit, handles success & error, ignores stale switch
    let selected = 'GH-69';
    let retryState = { identifier: null, status: 'idle', message: null };
    const transitions = [];
    const refreshed = [];
    let resolvePending;
    const triggerRetry = createRetryController({
      getSelected: () => selected,
      getRetryState: () => retryState,
      setRetryState: (next) => {
        retryState = next;
        transitions.push(next);
      },
      requestRetry: (identifier) => new Promise((resolve) => {
        resolvePending = () => resolve({ ok: true, status: 202, payload: { queued: true, issue_identifier: identifier } });
      }),
      refreshDetail: (identifier) => refreshed.push(identifier),
    });

    const first = triggerRetry('GH-69');
    assert.equal(retryState.status, 'submitting');
    // Duplicate click while submitting is ignored
    const duplicate = await triggerRetry('GH-69');
    assert.equal(duplicate, null);
    resolvePending();
    await first;
    assert.equal(retryState.status, 'success');
    assert.deepEqual(refreshed, ['GH-69']);
    assert.deepEqual(transitions.map((t) => t.status), ['submitting', 'success']);

    // API 409 error sets error state and refreshes detail
    const triggerConflict = createRetryController({
      getSelected: () => selected,
      getRetryState: () => retryState,
      setRetryState: (next) => { retryState = next; },
      requestRetry: async () => ({ ok: false, status: 409, code: 'issue_already_running', message: 'active' }),
      refreshDetail: (identifier) => refreshed.push(identifier),
    });
    await triggerConflict('GH-69');
    assert.equal(retryState.status, 'error');
    assert.equal(retryState.message, 'Une tentative est déjà en cours pour ce ticket.');
    assert.deepEqual(refreshed, ['GH-69', 'GH-69']);

    // Switching tickets while in-flight does not overwrite the new ticket's retry state
    let resolveStale;
    retryState = { identifier: null, status: 'idle', message: null };
    const triggerStale = createRetryController({
      getSelected: () => selected,
      getRetryState: () => retryState,
      setRetryState: (next) => { retryState = next; },
      requestRetry: () => new Promise((resolve) => { resolveStale = () => resolve({ ok: true, status: 202 }); }),
      refreshDetail: (identifier) => refreshed.push(identifier),
    });
    const staleCall = triggerStale('GH-69');
    selected = 'GH-70';
    retryState = { identifier: null, status: 'idle', message: null };
    resolveStale();
    await staleCall;
    assert.equal(retryState.status, 'idle');
  });
});
