import { For, Show, batch, createEffect, createMemo, createSignal, onCleanup, onMount } from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { catalogTotals, trackerContext } from './catalog.js';
import Hub from './Hub.jsx';
import { groups, issueQueue, matchesIssue } from './filters.js';
import { duration, exactDuration, plural } from './format.js';
import { connectionLabels, labels, reason } from './labels.js';
import ConfirmButton from './ConfirmButton.jsx';
import {
  connectCatalog,
  connectDashboard,
  fetchIssueDetail,
  loadWorkflowCatalog,
  postOperator,
  retryIssue,
} from './live.js';
import Metrics, { TelemetryCard } from './Metrics.jsx';
import TicketDetail, { createRetryController } from './TicketDetail.jsx';
import { QueueStatus, ResumeStatus, activityText } from './TicketStatus.jsx';

function nestedWorkflow(pathname = globalThis.location?.pathname ?? '/') {
  return /^\/workflows\/\d+\/?$/.test(pathname);
}

export function operatorMessage(action, result) {
  if (result?.ok) {
    if (action === 'refresh') {
      return result.payload?.coalesced ? 'Rafraîchissement déjà en cours.' : 'Rafraîchissement demandé.';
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

const tabs = [['all', 'Toutes'], ...groups.slice(0, 4)];
const icons = {
  running: 'M3 5l7 7-7 7M12 19h9',
  retrying: 'M12 2a10 10 0 1 0 .01 0M12 6v6l4 2',
  failed: 'M12 2a10 10 0 1 0 .01 0M12 6v7m0 3v2',
  ready: 'M6 8v14M6 2a3 3 0 1 0 .01 0M18 16V9l-5-5m0 0h6m-6 0v6M18 16a3 3 0 1 0 .01 0',
};
function Icon(props) {
  return (
    <svg
      width="14"
      height="14"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      aria-hidden="true"
    >
      <path d={props.path} />
    </svg>
  );
}

function IssueRow(props) {
  const row = () => props.row;
  const running = () => row().bucket === 'running';
  const seconds = () => (running() ? row().seconds_running + props.elapsed : row().last_attempt?.seconds_running);
  const message = () =>
    reason(row().reason || row().resume_reason || row().last_result?.reason || row().last_event?.reason || '') ||
    labels[row().last_event?.event] ||
    row().last_event?.event ||
    '';
  return (
    <button
      type="button"
      class="issue-row"
      data-bucket={row().bucket}
      data-selected={props.selected}
      aria-pressed={props.selected}
      onClick={() => props.select(row().issue_identifier)}
    >
      <span class="issue-row-top">
        <span class="ticket-id">{row().issue_identifier}</span>
        <span class="issue-title">{row().issue_title}</span>
        <QueueStatus row={row()} now={props.now} />
      </span>
      <span class="issue-row-meta">
        <Show
          when={running() && row().current_activity}
          fallback={
            <span
              class="issue-reason"
              data-tone={row().bucket === 'failed' ? 'failure' : row().bucket === 'retrying' ? 'warning' : undefined}
            >
              {pullNumber(row().review?.pull_url)} {message()}
              <Show when={row().attempt && !running()}> · Tentative {row().attempt}</Show>
              <Show when={row().last_event?.reason}>
                <span class="sr-only">{reason(row().last_event.reason)}</span>
              </Show>
            </span>
          }
        >
          <span class="issue-live-cmd">
            <span class="cmd-text">{activityText(row().current_activity)}</span>
          </span>
        </Show>
        <span class="issue-right-meta">
          <Show when={running()}>
            {row().max_turns ? `Tour ${row().turn_count}/${row().max_turns}` : plural(row().turn_count, 'tour')}
          </Show>
          <Show when={seconds() != null}>
            <span title={exactDuration(seconds())}>{duration(seconds())}</span>
          </Show>
        </span>
      </span>
    </button>
  );
}

export function SnapshotView(props) {
  const [filter, setFilter] = createSignal('all');
  const [query, setQuery] = createSignal('');
  const [system, setSystem] = createSignal(false);
  const media = globalThis.matchMedia?.('(max-width: 900px)');
  const [mobile, setMobile] = createSignal(media?.matches ?? false);
  const [open, setOpen] = createSignal(false);
  const queue = createMemo(() => issueQueue(props.snapshot));
  const rows = (id) => queue().filter((row) => id === 'all' || row.bucket === id);
  const visible = createMemo(() => rows(filter()).filter((row) => matchesIssue(row, query())));
  const elapsed = () => (props.live ? Math.max(0, props.now - Date.parse(props.snapshot.generated_at)) / 1000 : 0);
  let search, list, inspector;
  function close() {
    const previous = list.querySelector('[data-selected=true]');
    setOpen(false);
    if (mobile()) props.onSelect(null);
    queueMicrotask(() => (previous ?? search).focus());
  }
  function select(id) {
    props.onSelect(id);
    if (mobile()) {
      setOpen(true);
      queueMicrotask(() => inspector.querySelector('.mobile-close-btn')?.focus());
    }
  }
  createEffect(() => {
    if (mobile() && !open()) return;
    if (!visible().some((row) => row.issue_identifier === props.selected)) {
      if (!visible().length) setOpen(false);
      props.onSelect(visible()[0]?.issue_identifier ?? null);
    }
  });
  onMount(() => {
    const resize = () => {
      setMobile(media.matches);
      setOpen(false);
      if (media.matches) props.onSelect(null);
    };
    resize();
    function key(event) {
      if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
      if (event.key === 'Escape') {
        if (open()) close();
        else if (system()) setSystem(false);
        else search.blur();
        return;
      }
      if (event.target === search) return;
      if (event.key === '/' && !open()) {
        event.preventDefault();
        search.focus();
      }
      if (['ArrowDown', 'ArrowUp'].includes(event.key) && visible().length) {
        event.preventDefault();
        const index = visible().findIndex((row) => row.issue_identifier === props.selected);
        const next = Math.max(0, Math.min(visible().length - 1, index + (event.key === 'ArrowDown' ? 1 : -1)));
        select(visible()[next].issue_identifier);
        if (!mobile()) list.querySelectorAll('.issue-row')[next]?.focus();
      }
    }
    media.addEventListener('change', resize);
    window.addEventListener('keydown', key);
    onCleanup(() => {
      media.removeEventListener('change', resize);
      window.removeEventListener('keydown', key);
    });
  });
  const nextRetry = createMemo(() =>
    Math.min(
      ...rows('retrying')
        .map((row) => Date.parse(row.due_at))
        .filter(Number.isFinite)
    )
  );
  const hints = {
    running: () =>
      props.snapshot.slots ? `${props.snapshot.slots.used}/${props.snapshot.slots.configured} créneaux` : '',
    retrying: () =>
      Number.isFinite(nextRetry()) ? `prochaine ${duration(Math.max(0, (nextRetry() - props.now) / 1000))}` : '',
    ready: () =>
      `${rows('ready').filter((row) => row.review?.ci?.status === 'success').length}/${rows('ready').length} CI OK`,
    failed: () => (rows('failed').length ? 'action requise' : ''),
  };
  return (
    <>
      <section class="kpi-strip" aria-label="Synthèse des tickets" inert={open()}>
        <For each={[groups[0], groups[1], groups[3], groups[2]]}>
          {([id, label, , tone]) => (
            <button
              type="button"
              class="kpi-card"
              data-tone={tone}
              aria-pressed={filter() === id}
              onClick={() => setFilter(filter() === id ? 'all' : id)}
            >
              <span>
                <span class="kpi-label">
                  <span class="kpi-dot" />
                  {label}
                </span>
                <span class="kpi-value-row">
                  <strong class="kpi-value">{rows(id).length}</strong>
                  <span class="kpi-sub">{hints[id]()}</span>
                </span>
              </span>
              <Icon path={icons[id]} />
            </button>
          )}
        </For>
        <TelemetryCard
          snapshot={props.snapshot}
          now={props.now}
          live={props.live}
          open={system()}
          toggle={() => setSystem(!system())}
        />
      </section>
      <section
        class="telemetry-drawer"
        id="telemetry"
        aria-label="Télémétrie Agents & Système"
        hidden={!system()}
        inert={open()}
      >
        <div class="drawer-col">
          <Metrics snapshot={props.snapshot} now={props.now} live={props.live} />
        </div>
        <div class="drawer-col">
          <h3>Limites de débit &amp; quotas</h3>
          <LimitList value={props.snapshot.rate_limits} />
          <For each={props.snapshot.running}>
            {(row) => (
              <Show when={row.resume_reason || row.quota_retry_at}>
                <span class="ticket-id">{row.issue_identifier}</span>
                <ResumeStatus row={row} now={props.now} />
              </Show>
            )}
          </For>
        </div>
        <div class="drawer-col">
          <h3>Workspaces isolés ({props.snapshot.running.length})</h3>
          <ul class="sys-list">
            <For each={props.snapshot.running} fallback={<li>Aucune copie active.</li>}>
              {(row) => (
                <li>
                  <span class="ticket-id">{row.issue_identifier}</span>
                  {copyStatus(row)}
                </li>
              )}
            </For>
          </ul>
        </div>
      </section>
      <main class="workspace">
        <section class="pane pane-master issue-master" inert={open()} aria-label="File des issues">
          <div class="pane-toolbar">
            <div class="filter-tabs">
              <For each={tabs}>
                {([id, label]) => (
                  <button type="button" class="filter-tab" aria-pressed={filter() === id} onClick={() => setFilter(id)}>
                    {label}
                    <span class="filter-count">{rows(id).length}</span>
                  </button>
                )}
              </For>
            </div>
            <label class="search-box">
              <span class="search-icon">⌕</span>
              <input
                ref={search}
                type="search"
                class="search-input"
                aria-label="Rechercher une issue"
                placeholder="Filtrer ID, titre, agent…"
                onInput={(e) => setQuery(e.currentTarget.value)}
              />
              <kbd class="kbd-hint">/</kbd>
            </label>
          </div>
          <div class="issue-list" ref={list}>
            <Show when={!visible().length}>
              <p class="empty">Aucune issue à afficher.</p>
            </Show>
            <For each={groups}>
              {([id, , label]) => {
                const items = createMemo(() => visible().filter((row) => row.bucket === id));
                return (
                  <Show when={items().length}>
                    <h2 class="group-label">
                      {label}
                      <span>{items().length}</span>
                    </h2>
                    <For each={items()}>
                      {(row) => (
                        <IssueRow
                          row={row}
                          now={props.now}
                          elapsed={elapsed()}
                          selected={row.issue_identifier === props.selected}
                          select={select}
                        />
                      )}
                    </For>
                  </Show>
                );
              }}
            </For>
          </div>
          <footer class="pane-footer">
            {visible().length} issues affichées sur {queue().length}
            <span class="kbd-legend">↑ ↓ naviguer · / rechercher</span>
          </footer>
        </section>
        <div ref={inspector} class="pane pane-detail issue-inspector" data-mobile-open={String(open())}>
          <Show when={props.selected} keyed fallback={<p class="empty">Aucune issue sélectionnée.</p>}>
            {(identifier) => (
              <TicketDetail
                identifier={identifier}
                detail={props.detail}
                status={props.status}
                snapshot={props.snapshot}
                now={props.now}
                live={props.live}
                retryState={props.retryState}
                onRetry={props.onRetry}
                onClose={close}
              />
            )}
          </Show>
        </div>
      </main>
    </>
  );
}

function ConnectionPill(props) {
  return (
    <span class="connection connection-pill" data-connection={props.connection} role="status" aria-live="polite">
      <span class="connection-dot" aria-hidden="true" />
      <Show when={props.connection === 'live'} fallback={connectionLabels[props.connection] ?? props.connection}>
        <span>SSE LIVE</span>
      </Show>
    </span>
  );
}

function OperatorControls(props) {
  const [pending, setPending] = createSignal(null);
  const [message, setMessage] = createSignal('');
  let timer;
  onCleanup(() => clearTimeout(timer));
  async function send(action) {
    clearTimeout(timer);
    setPending(action);
    setMessage(action === 'refresh' ? 'Rafraîchissement…' : 'Drain en cours…');
    const result = await postOperator(action, { path: action === 'drain' ? props.drainPath : undefined });
    setMessage(operatorMessage(action, result));
    setPending(null);
    timer = setTimeout(() => setMessage(''), 5000);
  }
  return (
    <>
      <Show when={props.refresh}>
        <button type="button" class="btn" id="btn-refresh" disabled={!!pending()} onClick={() => send('refresh')}>
          <Icon path="M21 3v6h-6M3 21v-6h6M4 10a8 8 0 0 1 15-3l2 2M3 15l2 2a8 8 0 0 0 15-3" />
          Rafraîchir
        </button>
      </Show>
      <ConfirmButton
        class="btn btn-accent"
        disabled={props.draining || !!pending()}
        pending={pending() === 'drain'}
        question="Confirmer le drain ?"
        onConfirm={() => send('drain')}
      >
        <Icon path="M12 2L1 21h22ZM12 8v6m0 2v2" />
        {props.draining ? 'Drain en cours' : props.drainLabel}
      </ConfirmButton>
      <span class="toast-inline" hidden={!message()} aria-live="polite">
        {message()}
      </span>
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
    refreshDetail: (identifier) => {
      void refreshDetail(identifier);
    },
  });

  function selectTicket(identifier) {
    if (selected() === identifier) return;
    if (!identifier) return closeDetail();
    batch(() => {
      setSelected(identifier);
      setRetryState(IDLE_RETRY);
      void refreshDetail(identifier, { reset: true });
    });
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
  }

  onMount(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    let alive = true;
    let disconnect = () => {};
    const applySnapshot = (next) => {
      const previous = selected();
      batch(() => {
        setState('snapshot', reconcile(next, { key: 'issue_id' }));
        setNow(Date.now());
      });
      const active = selected();
      if (active && active === previous) void refreshDetail(active);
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
    <div class={mode() === 'hub' ? 'shell' : 'app-shell'}>
      <Show
        when={mode() === 'hub' && catalog()}
        fallback={
          <Show
            when={mode() !== 'loading'}
            fallback={
              <p class="empty" role="status">
                Connexion…
              </p>
            }
          >
            <header class="topbar">
              <div class="brand">
                <Show when={nestedWorkflow()}>
                  <a class="back-link" href="/">
                    ← Workflows
                  </a>
                </Show>
                <span class="mark" aria-hidden="true">
                  M
                </span>
                <div class="brand-title">
                  <h1>{'MELOETTA // OPS'}</h1>
                  <span class="brand-context">{context().repository}</span>
                  <span class="tracker-chip">{context().tracker}</span>
                </div>
              </div>
              <div class="topbar-actions">
                <Show when={state.snapshot?.slots}>
                  {(slots) => (
                    <span class="slots-pill">
                      SLOTS {slots().used}/{slots().configured}
                      <span class="slot-bars">
                        <For each={Array.from({ length: Math.min(slots().configured, 16) }, (_, i) => i)}>
                          {(i) => (
                            <span
                              class="slot-bar"
                              classList={{ filled: i < Math.ceil(slots().used * Math.min(1, 16 / slots().configured)) }}
                            />
                          )}
                        </For>
                      </span>
                    </span>
                  )}
                </Show>
                <ConnectionPill connection={connection()} />
                <OperatorControls
                  refresh
                  drainLabel="Drainer"
                  drainPath={undefined}
                  draining={state.snapshot?.draining}
                />
              </div>
            </header>

            <Show
              when={state.snapshot}
              fallback={
                <p class="empty">{connection() === 'loading' ? 'Chargement de l’état…' : 'État indisponible.'}</p>
              }
            >
              {(snapshot) => (
                <SnapshotView
                  snapshot={snapshot()}
                  now={now()}
                  live={connection() === 'live'}
                  selected={selected()}
                  onSelect={selectTicket}
                  detail={detail()}
                  status={detailStatus()}
                  retryState={retryState()}
                  onRetry={handleRetry}
                />
              )}
            </Show>
          </Show>
        }
      >
        <div class="hub-shell">
          <header class="topbar">
            <div class="brand">
              <span class="mark" aria-hidden="true">
                M
              </span>
              <div>
                <h1>{'MELOETTA // INSTANCE'}</h1>
                <p class="context">
                  {catalogTotals(catalog()).loaded} workflows chargés · {globalThis.location?.host}
                </p>
              </div>
            </div>
            <div class="topbar-actions">
              <Show when={hubSlots()}>
                {(slots) => (
                  <span class="pill">
                    SLOTS INSTANCE {slots().used} / {slots().configured}
                  </span>
                )}
              </Show>
              <ConnectionPill connection={connection()} />
              <OperatorControls
                drainLabel="Drainer l'instance"
                drainPath="/workflows/1/api/v1/drain"
                draining={catalog()?.draining}
              />
            </div>
          </header>
          <main class="shell-body">
            <Hub catalog={catalog()} now={now()} receivedAt={receivedAt()} live={connection() === 'live'} />
          </main>
          <footer class="instance-footer">
            <span class="mono">
              meloetta {catalog().version} · API locale {globalThis.location?.host}
            </span>
            <span>
              Workspaces isolés : {hubSlots()?.used ?? 0}{' '}
              {(hubSlots()?.used ?? 0) > 1 ? 'copies actives' : 'copie active'}
              {' · '}Drain : {catalog().draining ? 'en cours' : 'inactif'}
            </span>
          </footer>
        </div>
      </Show>
    </div>
  );
}
