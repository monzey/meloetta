import { For, Show, batch, createEffect, createMemo, createSignal, onCleanup, onMount } from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { catalogTotals, trackerContext } from './catalog.js';
import Hub from './Hub.jsx';
import { visibleResults } from './filters.js';
import { countdown, duration, exactDuration, exactTokens, plural, shortDuration, tokens as formatTokens } from './format.js';
import { agents, connectionLabels, labels, reason } from './labels.js';
import { connectCatalog, connectDashboard, fetchIssueDetail, loadWorkflowCatalog, postOperator, retryIssue } from './live.js';
import Metrics from './Metrics.jsx';
import TicketDetail, { createRetryController } from './TicketDetail.jsx';
import {
  AgentBadge, AttemptStatus, CiStatus, CurrentActivity, ResultStatus, ResumeStatus, RetryStatus,
} from './TicketStatus.jsx';

const PAGE_SIZE = 7;
const FILTERS = [
  { id: 'all', label: 'TOUS' },
  { id: 'ready', label: 'PR PRÊTES' },
  { id: 'failed', label: 'ÉCHECS' },
];

function nestedWorkflow(pathname = globalThis.location?.pathname ?? '/') {
  return /^\/workflows\/\d+\/?$/.test(pathname);
}

export function operatorMessage(action, result) {
  if (result?.ok) {
    if (action === 'refresh') {
      return result.payload?.coalesced
        ? 'Rafraîchissement déjà en cours.'
        : 'Rafraîchissement demandé.';
    }
    const active = result.payload?.active_attempts;
    return active
      ? `Drain demandé. ${active} tentative${active > 1 ? 's' : ''} encore active${active > 1 ? 's' : ''}.`
      : 'Drain demandé. Aucune tentative active.';
  }
  switch (result?.code) {
    case 'forbidden_origin':
      return 'Requête refusée : origine non autorisée.';
    case 'orchestrator_unavailable':
      return 'L’orchestrateur est indisponible.';
    case 'invalid_request':
      return 'Requête refusée.';
    case 'network_error':
      return 'Impossible de joindre le serveur local.';
    default:
      return result?.message || 'Action impossible.';
  }
}

function TicketIdentity(props) {
  return (
    <div class="ticket-identity">
      <h3>
        <Show when={props.row.issue_url} fallback={<span class="ticket-id">{props.row.issue_identifier}</span>}>
          <a class="ticket-id" href={props.row.issue_url}>{props.row.issue_identifier}</a>
        </Show>
      </h3>
      <Show when={props.row.issue_title}>
        <p class="ticket-title">{props.row.issue_title}</p>
      </Show>
    </div>
  );
}

function pullNumber(url) {
  const match = String(url ?? '').match(/\/pull\/(\d+)/);
  return match ? `#${match[1]}` : '';
}

function copyStatus(row) {
  if (row.review?.pull_url) return 'PR publiée';
  if (row.phase === 'handing_off') return 'remise en revue';
  if (row.quota_retry_at || String(row.resume_reason ?? '').includes('quota')) return 'en attente';
  return 'copie active';
}

function ResultAgent(props) {
  const seconds = () => props.attempt.seconds_running;
  return (
    <>
      {agents[props.attempt.agent_kind] ?? props.attempt.agent_kind ?? '—'}
      <Show when={seconds() != null}>
        {' · '}<span title={exactDuration(seconds())}>{shortDuration(seconds())}</span>
      </Show>
    </>
  );
}

function DetailButton(props) {
  return (
    <button
      type="button"
      class="detail-trigger button button-primary"
      aria-expanded={props.selected === props.row.issue_identifier}
      onClick={() => props.onSelect?.(props.row.issue_identifier)}
    >
      Détails
    </button>
  );
}

function LimitList(props) {
  const entries = createMemo(() => Object.entries(props.value ?? {}));
  return (
    <Show when={entries().length > 0} fallback={<p class="empty">Aucune limite de débit observée.</p>}>
      <dl class="limit-list">
        <For each={entries()}>
          {([key, value]) => (
            <div>
              <dt class="mono">{key}</dt>
              <dd class="mono">{typeof value === 'object' ? JSON.stringify(value) : String(value)}</dd>
            </div>
          )}
        </For>
      </dl>
    </Show>
  );
}

export function SnapshotView(props) {
  const [filter, setFilter] = createSignal('all');
  const [page, setPage] = createSignal(0);
  const [mobile, setMobile] = createSignal(false);
  onMount(() => {
    const query = window.matchMedia('(max-width: 48rem)');
    const update = () => { setMobile(query.matches); setPage(0); };
    update();
    query.addEventListener('change', update);
    onCleanup(() => query.removeEventListener('change', update));
  });
  const pageSize = () => mobile() ? 3 : PAGE_SIZE;
  createEffect(() => {
    filter();
    setPage(0);
  });
  const results = createMemo(() => visibleResults(props.snapshot.issues, filter()));
  const pageCount = createMemo(() => Math.max(1, Math.ceil(results().length / pageSize())));
  createEffect(() => setPage((value) => Math.min(value, pageCount() - 1)));
  const pageRows = createMemo(() => {
    const start = page() * pageSize();
    return results().slice(start, start + pageSize());
  });
  const ready = createMemo(() => props.snapshot.issues.filter((row) => row.last_result?.event === 'review_ready').length);
  const failed = createMemo(() => props.snapshot.issues.filter((row) => {
    const event = row.last_result?.event;
    return event === 'failed' || event === 'retryable_failure';
  }).length);
  const slots = () => props.snapshot.slots;
  const elapsed = () => props.live
    ? Math.max(0, props.now - Date.parse(props.snapshot.generated_at)) / 1000
    : 0;
  const quotas = createMemo(() => (props.snapshot.running ?? []).filter((row) => row.quota_retry_at || String(row.resume_reason ?? '').includes('quota')));
  const nextRetryAt = createMemo(() => {
    const times = (props.snapshot.retrying ?? []).map((row) => Date.parse(row.due_at)).filter(Number.isFinite);
    return times.length ? Math.min(...times) : null;
  });

  return (
    <div class="ops">
      <aside class="ops-side">
        <section class="panel" aria-labelledby="workflow-state">
          <header class="panel-heading">
            <h2 id="workflow-state">État workflow</h2>
            <Show when={slots()?.configured}>
              <span class="pill">SLOTS {slots().used ?? props.snapshot.counts.running}/{slots().configured}</span>
            </Show>
          </header>
          <dl class="kpi-grid" aria-label="Synthèse des tickets">
            <div class="kpi" data-tone="info"><dt>Actives<Show when={slots()?.configured}><span class="mobile-slots"> ({slots().used}/{slots().configured})</span></Show></dt><dd>{props.snapshot.counts.running}</dd></div>
            <div class="kpi"><dt>Relances</dt><dd>{props.snapshot.counts.retrying}</dd></div>
            <div class="kpi"><dt>PR prêtes</dt><dd>{ready()}</dd></div>
            <div class="kpi" data-tone="danger"><dt>Échecs</dt><dd>{failed()}</dd></div>
          </dl>
          <Metrics snapshot={props.snapshot} now={props.now} live={props.live} part="totals" totalsId="workflow-tokens" />
        </section>

        <section class="panel" aria-labelledby="retrying">
          <header class="panel-heading">
            <h2 id="retrying">Relances <span class="section-count">{props.snapshot.counts.retrying}</span></h2>
            <Show when={nextRetryAt() != null}>
              <strong class="countdown panel-countdown" title={exactDuration((nextRetryAt() - props.now) / 1000)}>
                {countdown((nextRetryAt() - props.now) / 1000)}
              </strong>
            </Show>
          </header>
          <For each={props.snapshot.retrying} fallback={<p class="empty">Aucune relance planifiée.</p>}>
            {(row) => (
              <article class="subcard">
                <p class="mono retry-id">
                  <span class="retry-kicker">Relance · </span>
                  <Show when={row.issue_url} fallback={<span class="ticket-id">{row.issue_identifier}</span>}>
                    <a class="ticket-id" href={row.issue_url}>{row.issue_identifier}</a>
                  </Show>
                  <span class="retry-attempt">{' · '}Tentative {row.attempt}</span>
                  <Show when={row.agent_kind}> · <AgentBadge kind={row.agent_kind} /></Show>
                </p>
                <p class="ticket-title">{row.issue_title}</p>
                <RetryStatus row={row} now={props.now} />
                <DetailButton row={row} selected={props.selected} onSelect={props.onSelect} />
              </article>
            )}
          </For>
        </section>

        <section class="panel" aria-labelledby="agents-panel">
          <h2 id="agents-panel" class="sr-only">Agents et limites</h2>
          <Metrics snapshot={props.snapshot} now={props.now} live={props.live} part="agents" agentsId="agents-heading" />
          <section class="limits" aria-labelledby="limits">
            <h3 id="limits">Limites de débit &amp; système</h3>
            <LimitList value={props.snapshot.rate_limits} />
            <Show when={quotas().length > 0}>
              <ul class="quota-list">
                <For each={quotas()}>
                  {(row) => <li><span class="ticket-id">{row.issue_identifier}</span> · {reason(row.resume_reason)}</li>}
                </For>
              </ul>
            </Show>
            <h3>Workspaces isolés ({props.snapshot.running.length})</h3>
            <Show when={props.snapshot.running.length > 0} fallback={<p class="empty">Aucune copie active.</p>}>
              <ul class="copy-list">
                <For each={props.snapshot.running}>
                  {(row) => (
                    <li>
                      <span class="ticket-id">{row.issue_identifier}</span>
                      <span class="copy-status">{copyStatus(row)}</span>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          </section>
        </section>
      </aside>

      <div class="ops-main">
        <section class="panel" aria-labelledby="running">
          <header class="panel-heading">
            <h2 id="running">Tentatives actives <span class="section-count">{props.snapshot.counts.running}</span></h2>
            <Show when={slots()?.configured}>
              <span class="metadata">STREAM {props.live ? 'TEMPS RÉEL' : 'EN PAUSE'} · {slots().used} / {slots().configured} CRÉNEAUX</span>
            </Show>
          </header>
          <For each={props.snapshot.running} fallback={<p class="empty">Aucune tentative active.</p>}>
            {(row) => (
              <article class="subcard attempt-card" data-selected={props.selected === row.issue_identifier}>
                <header class="attempt-head">
                  <TicketIdentity row={row} />
                  <div class="ticket-actions">
                    <Show when={row.review?.pull_url}>
                      <a href={row.review.pull_url} aria-label={`PR de ${row.issue_identifier}`}>PR {pullNumber(row.review.pull_url) || '↗'}</a>
                    </Show>
                    <CiStatus review={row.review} now={props.now} compact />
                    <DetailButton row={row} selected={props.selected} onSelect={props.onSelect} />
                  </div>
                </header>
                <div class="attempt-line">
                  <AttemptStatus row={row} />
                  <p class="attempt-metrics-line mono">
                    <Show when={row.turn_count != null}>
                      <span class="mobile-tour">
                        <Show when={row.max_turns} fallback={plural(row.turn_count ?? 0, 'tour')}>
                          Tour {row.turn_count}/{row.max_turns}
                        </Show>
                        {' · '}
                      </span>
                    </Show>
                    <span title={exactDuration(row.seconds_running + elapsed())}>{duration(row.seconds_running + elapsed())}</span>
                    {' · '}
                    <span title={exactTokens(row.tokens?.input_tokens)}>{formatTokens(row.tokens?.input_tokens)} in</span>
                    {' / '}
                    <span title={exactTokens(row.tokens?.output_tokens)}>{formatTokens(row.tokens?.output_tokens)} out</span>
                    <Show when={row.review?.pull_url}>
                      <a class="mobile-pr" href={row.review.pull_url}>{' · '}PR {pullNumber(row.review.pull_url) || '↗'}</a>
                    </Show>
                  </p>
                </div>
                <CurrentActivity step={row.current_activity} now={props.now} />
                <ResumeStatus row={row} now={props.now} />
                <Show when={row.last_event && !row.current_activity}>
                  <p class="metadata">{labels[row.last_event.event] ?? row.last_event.event}</p>
                </Show>
              </article>
            )}
          </For>
        </section>

        <section class="panel" aria-labelledby="results">
          <header class="panel-heading">
            <h2 id="results">Derniers résultats <span class="section-count">{results().length}</span></h2>
            <fieldset class="filters" aria-label="Filtrer les résultats">
              <For each={FILTERS}>
                {(item) => (
                  <button
                    type="button"
                    class="filter"
                    aria-pressed={filter() === item.id}
                    onClick={() => setFilter(item.id)}
                  >
                    {item.label}
                  </button>
                )}
              </For>
            </fieldset>
          </header>
          <Show when={pageRows().length > 0} fallback={<p class="empty">Aucun ticket traité.</p>}>
            <div class="results-table">
              <table>
                <thead>
                  <tr>
                    <th>ID</th>
                    <th>TICKET</th>
                    <th>STATUT</th>
                    <th>AGENT</th>
                    <th>ACTION</th>
                  </tr>
                </thead>
                <tbody>
                  <For each={pageRows()}>
                    {(row) => (
                      <tr>
                        <td class="col-id"><span class="ticket-id">{row.issue_identifier}</span></td>
                        <td class="col-ticket">
                          <span class="ticket-title">{row.issue_title}</span>
                          <span class="sr-only">
                            {row.last_result?.reason ? reason(row.last_result.reason) : ''}
                            {' '}
                            {row.last_event?.reason ? reason(row.last_event.reason) : ''}
                          </span>
                        </td>
                        <td class="col-status">
                          <ResultStatus result={row.last_result} compact ci={row.review?.ci} />
                        </td>
                        <td class="col-agent mono">
                          <ResultAgent attempt={row.last_attempt ?? row} />
                        </td>
                        <td class="col-action"><DetailButton row={row} selected={props.selected} onSelect={props.onSelect} /></td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </div>
          </Show>
          <p class="table-foot">
            Affichage {results().length ? page() * pageSize() + 1 : 0}–{page() * pageSize() + pageRows().length} sur {results().length} tickets
          </p>
          <Show when={pageCount() > 1}>
            <div class="pager">
              <button type="button" disabled={page() === 0} onClick={() => setPage(page() - 1)}>Précédent</button>
              <span>{page() + 1} / {pageCount()}</span>
              <button type="button" disabled={page() + 1 >= pageCount()} onClick={() => setPage(page() + 1)}>Suivant</button>
            </div>
          </Show>
        </section>
      </div>
    </div>
  );
}

function ConnectionPill(props) {
  return (
    <span class="connection" data-connection={props.connection} role="status" aria-live="polite">
      <span class="connection-dot" aria-hidden="true" />
      <Show when={props.connection === 'live'} fallback={connectionLabels[props.connection] ?? props.connection}>
        <span><span class="desktop-only">SSE </span>LIVE</span>
      </Show>
    </span>
  );
}

function OperatorControls(props) {
  const [expanded, setExpanded] = createSignal(false);
  const [refreshState, setRefreshState] = createSignal({ status: 'idle', message: null });
  const [drainArmed, setDrainArmed] = createSignal(false);
  const [drainState, setDrainState] = createSignal({ status: 'idle', message: null });
  const draining = () => props.draining;

  async function refresh() {
    setRefreshState({ status: 'pending', message: 'Rafraîchissement…' });
    const result = await postOperator('refresh');
    setRefreshState({ status: result.ok ? 'success' : 'error', message: operatorMessage('refresh', result) });
  }

  async function drain() {
    if (!drainArmed()) {
      setDrainArmed(true);
      setDrainState({ status: 'confirm', message: 'Confirmer le drain arrête les nouvelles tentatives.' });
      return;
    }
    setDrainArmed(false);
    setDrainState({ status: 'pending', message: 'Drain en cours…' });
    const result = await postOperator('drain', { path: props.drainPath });
    setDrainState({ status: result.ok ? 'success' : 'error', message: operatorMessage('drain', result) });
  }

  return (
    <>
      <button type="button" class="operator-toggle" aria-label="Actions du workflow" aria-expanded={expanded()} onClick={() => setExpanded(!expanded())}>
        ⋯
      </button>
      <div class="operator-controls" data-expanded={expanded()}>
        <Show when={props.refresh}>
          <button type="button" class="button" aria-busy={refreshState().status === 'pending' ? 'true' : undefined} onClick={() => { void refresh(); }}>
            Rafraîchir
          </button>
        </Show>
        <button
          type="button"
          class="button button-primary"
          aria-busy={drainState().status === 'pending' ? 'true' : undefined}
          disabled={draining() || drainState().status === 'pending'}
          onClick={() => { void drain(); }}
        >
          {drainArmed() ? 'Confirmer le drain' : props.drainLabel}
        </button>
        <Show when={draining()}>
          <span class="pill" data-tone="warning" role="status">Drain en cours</span>
        </Show>
        <Show when={refreshState().message}>
          <p class="operator-feedback" role="status" aria-live="polite" data-tone={refreshState().status === 'error' ? 'failure' : 'info'}>
            {refreshState().message}
          </p>
        </Show>
        <Show when={drainState().message}>
          <p
            class="operator-feedback"
            role={drainState().status === 'error' ? 'alert' : 'status'}
            aria-live="polite"
            data-tone={drainState().status === 'error' ? 'failure' : 'info'}
          >
            {drainState().message}
          </p>
        </Show>
      </div>
    </>
  );
}

export default function App() {
  const [state, setState] = createStore({ snapshot: null });
  const [connection, setConnection] = createSignal('loading');
  const [now, setNow] = createSignal(Date.now());
  const [mode, setMode] = createSignal('loading');
  const [catalog, setCatalog] = createSignal(null);
  const [receivedAt, setReceivedAt] = createSignal(Date.now());
  const IDLE_RETRY = { identifier: null, status: 'idle', message: null };
  const [selected, setSelected] = createSignal(null);
  const [detail, setDetail] = createSignal(null);
  const [detailStatus, setDetailStatus] = createSignal('idle');
  const [retryState, setRetryState] = createSignal(IDLE_RETRY);

  let detailOverlay;
  let detailAbort = null;
  let detailSeq = 0;

  async function refreshDetail(identifier, { reset = false } = {}) {
    detailAbort?.abort();
    const controller = new AbortController();
    detailAbort = controller;
    const seq = ++detailSeq;
    if (reset) {
      batch(() => {
        setDetail(null);
        setDetailStatus('loading');
      });
    }
    const result = await fetchIssueDetail(identifier, { signal: controller.signal });
    if (result.aborted || seq !== detailSeq || selected() !== identifier) return;
    if (result.ok) {
      batch(() => {
        setDetail(result.detail);
        setDetailStatus('ready');
      });
    } else if (result.notFound) {
      batch(() => {
        setDetail(null);
        setDetailStatus('not_found');
      });
    } else {
      setDetailStatus('error');
    }
  }

  const handleRetry = createRetryController({
    getSelected: selected,
    getRetryState: retryState,
    setRetryState,
    requestRetry: retryIssue,
    refreshDetail: (identifier) => { void refreshDetail(identifier); },
  });

  function selectTicket(identifier) {
    if (selected() === identifier) {
      closeDetail();
      return;
    }
    batch(() => {
      setSelected(identifier);
      setRetryState(IDLE_RETRY);
    });
    detailOverlay.showModal();
    void refreshDetail(identifier, { reset: true });
  }

  function closeDetail() {
    detailAbort?.abort();
    detailSeq += 1;
    batch(() => {
      setSelected(null);
      setDetail(null);
      setDetailStatus('idle');
      setRetryState(IDLE_RETRY);
    });
    detailOverlay.close();
  }

  onMount(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    let alive = true;
    let disconnect = () => {};
    const applySnapshot = (next) => {
      batch(() => {
        setState('snapshot', reconcile(next, { key: 'issue_id' }));
        setNow(Date.now());
      });
      const active = selected();
      if (active) void refreshDetail(active);
    };
    const startOps = () => {
      disconnect();
      disconnect = connectDashboard({ update: applySnapshot, status: setConnection });
    };
    if (nestedWorkflow()) {
      setMode('ops');
      startOps();
    } else {
      void loadWorkflowCatalog().then((loaded) => {
        if (!alive) return;
        if (loaded) {
          setCatalog(loaded);
          setReceivedAt(Date.now());
          setMode('hub');
          disconnect();
          disconnect = connectCatalog({
            update: (next) => {
              setCatalog(next);
              setReceivedAt(Date.now());
              setNow(Date.now());
            },
            status: setConnection,
          });
          return;
        }
        setMode('ops');
        startOps();
      });
    }
    onCleanup(() => {
      alive = false;
      clearInterval(timer);
      detailAbort?.abort();
      disconnect();
    });
  });

  const context = () => trackerContext(state.snapshot?.workflow?.tracker || 'Workflow');
  const hubSlots = () => {
    const current = catalog();
    if (!current) return null;
    return current.slots;
  };

  return (
    <div class="shell">
      <Show when={mode() === 'hub' && catalog()} fallback={
        <Show when={mode() !== 'loading'} fallback={<p class="empty" role="status">Connexion…</p>}>
          <header class="topbar">
            <div class="brand">
              <Show when={nestedWorkflow()}>
                <a class="back-link" href="/">
                  <span class="back-full">← Workflows</span>
                  <span class="back-short">WF ▾</span>
                </a>
              </Show>
              <span class="mark" aria-hidden="true">M</span>
              <div>
                <h1>MELOETTA<span class="desktop-only">{' // OPS'}</span></h1>
                <p class="context">{context().repository}<span class="desktop-only"> [{context().tracker}]</span></p>
              </div>
            </div>
            <div class="topbar-actions">
              <ConnectionPill connection={connection()} />
              <OperatorControls
                refresh
                drainLabel="Drainer"
                drainPath={undefined}
                draining={state.snapshot?.draining}
              />
            </div>
          </header>
          <main class="shell-body">
            <Show when={state.snapshot} fallback={
              <p class="empty">{connection() === 'loading' ? 'Chargement de l’état…' : 'État indisponible.'}</p>
            }>
              {(snapshot) => (
                <SnapshotView
                  snapshot={snapshot()}
                  now={now()}
                  live={connection() === 'live'}
                  selected={selected()}
                  onSelect={selectTicket}
                />
              )}
            </Show>
          </main>
        </Show>
      }>
        <div class="hub-shell">
          <header class="topbar">
            <div class="brand">
              <span class="mark" aria-hidden="true">M</span>
              <div>
                <h1>{'MELOETTA // INSTANCE'}</h1>
                <p class="context">{catalogTotals(catalog()).loaded} workflows chargés · {globalThis.location?.host}</p>
              </div>
            </div>
            <div class="topbar-actions">
              <Show when={hubSlots()}>
                {(slots) => <span class="pill">SLOTS INSTANCE {slots().used} / {slots().configured}</span>}
              </Show>
              <ConnectionPill connection={connection()} />
              <OperatorControls drainLabel="Drainer l'instance" drainPath="/workflows/1/api/v1/drain" draining={catalog()?.draining} />
            </div>
          </header>
          <main class="shell-body">
            <Hub catalog={catalog()} now={now()} receivedAt={receivedAt()} live={connection() === 'live'} />
          </main>
          <footer class="instance-footer">
            <span class="mono">meloetta {catalog().version} · API locale {globalThis.location?.host}</span>
            <span>
              Workspaces isolés : {hubSlots()?.used ?? 0} {(hubSlots()?.used ?? 0) > 1 ? 'copies actives' : 'copie active'}
              {' · '}Drain : {catalog().draining ? 'en cours' : 'inactif'}
            </span>
          </footer>
        </div>
      </Show>

      <dialog
        ref={detailOverlay}
        class="detail-overlay"
        aria-labelledby="ticket-detail-heading"
        onCancel={(event) => {
          event.preventDefault();
          closeDetail();
        }}
        onClick={(event) => { if (event.target === event.currentTarget) closeDetail(); }}
        onKeyDown={(event) => {
          if (event.key === 'Escape') closeDetail();
        }}
      >
        <Show when={selected()}>
          {(identifier) => (
            <TicketDetail
              identifier={identifier()}
              detail={detail()}
              status={detailStatus()}
              snapshot={state.snapshot}
              now={now()}
              live={connection() === 'live'}
              retryState={retryState()}
              onRetry={handleRetry}
              onClose={closeDetail}
            />
          )}
        </Show>
      </dialog>
    </div>
  );
}
