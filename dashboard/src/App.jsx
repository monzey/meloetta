import { For, Show, batch, createSignal, onCleanup, onMount } from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { connectDashboard, fetchIssueDetail, retryIssue } from './live.js';
import Metrics from './Metrics.jsx';
import TicketDetail, { createRetryController } from './TicketDetail.jsx';
import { number } from './format.js';
import { connectionLabels, labels, reason } from './labels.js';
import {
  AttemptStatus, CiStatus, CurrentActivity, ResultStatus, ResumeStatus, RetryStatus, Timestamp,
} from './TicketStatus.jsx';

function Ticket(props) {
  return (
    <div class="ticket-heading">
      <div class="ticket-identity">
        <h3>
          <Show when={props.row.issue_url} fallback={props.row.issue_identifier}>
            <a href={props.row.issue_url}>{props.row.issue_identifier}</a>
          </Show>
        </h3>
        <Show when={props.row.issue_title}>
          <span class="ticket-title">{props.row.issue_title}</span>
        </Show>
      </div>
      <div class="ticket-actions">
        <Show when={props.row.review}>
          <a href={props.row.review.pull_url} aria-label={`PR de ${props.row.issue_identifier}`}>PR</a>
        </Show>
        <button
          type="button"
          class="detail-trigger"
          aria-expanded={props.selected === props.row.issue_identifier}
          onClick={() => props.onSelect?.(props.row.issue_identifier)}
        >
          Détails
        </button>
      </div>
    </div>
  );
}

function EventDetails(props) {
  const event = () => props.row.last_event;
  return (
    <footer class="ticket-footer">
      <p class="status-row metadata">
        <span>{labels[event().event] ?? event().event}</span>
        <Timestamp value={event().at} now={props.now} />
      </p>
      <Show when={event().reason && !props.reasonAlreadyShown}>
        <p class="metadata">{reason(event().reason)}</p>
      </Show>
      <CiStatus review={props.row.review} now={props.now} showLink />
    </footer>
  );
}

function Summary(props) {
  const results = () => props.snapshot.issues.map((row) => row.last_result?.event);
  const counters = () => [
    { label: 'Tentatives actives', value: props.snapshot.counts.running, tone: 'info' },
    { label: 'Relances', value: props.snapshot.counts.retrying, tone: 'warning' },
    { label: 'Tickets suivis', value: props.snapshot.issues.length },
    { label: 'PR prêtes', value: results().filter((event) => event === 'review_ready').length, tone: 'success' },
    { label: 'Échecs', value: results().filter((event) => event === 'failed' || event === 'retryable_failure').length, tone: 'failure' },
  ];
  return (
    <dl class="summary-metrics" aria-label="Synthèse des tickets">
      <For each={counters()}>
        {(counter) => (
          <div class="summary-counter" data-tone={counter.tone}>
            <dt>{counter.label}</dt>
            <dd>{number.format(counter.value)}</dd>
          </div>
        )}
      </For>
    </dl>
  );
}

export function SnapshotView(props) {
  return (
    <>
      <Summary snapshot={props.snapshot} />
      <Metrics snapshot={props.snapshot} now={props.now} live={props.live} />

      <div class="queues">
        <section aria-labelledby="running">
          <h2 id="running">Tentatives actives <span class="section-count">{number.format(props.snapshot.counts.running)}</span></h2>
          <For each={props.snapshot.running} fallback={<p class="empty">Aucune tentative active.</p>}>
            {(row) => (
              <article>
                <Ticket row={row} selected={props.selected} onSelect={props.onSelect} />
                <AttemptStatus row={row} />
                <CurrentActivity step={row.current_activity} now={props.now} />
                <Metrics snapshot={props.snapshot} now={props.now} live={props.live} attempt={row} />
                <ResumeStatus row={row} now={props.now} />
                <EventDetails row={row} now={props.now} />
              </article>
            )}
          </For>
        </section>

        <section aria-labelledby="retrying">
          <h2 id="retrying">Relances <span class="section-count">{number.format(props.snapshot.counts.retrying)}</span></h2>
          <For each={props.snapshot.retrying} fallback={<p class="empty">Aucune relance planifiée.</p>}>
            {(row) => (
              <article>
                <Ticket row={row} selected={props.selected} onSelect={props.onSelect} />
                <RetryStatus row={row} now={props.now} />
                <CurrentActivity step={row.current_activity} now={props.now} />
                <EventDetails row={row} now={props.now} reasonAlreadyShown={row.reason === row.last_event.reason} />
              </article>
            )}
          </For>
        </section>
      </div>

      <section aria-labelledby="results">
        <h2 id="results">Derniers résultats</h2>
        <div class="results">
          <For each={props.snapshot.issues} fallback={<p class="empty">Aucun ticket traité.</p>}>
            {(row) => (
              <article>
                <Ticket row={row} selected={props.selected} onSelect={props.onSelect} />
                <Show when={row.last_result} fallback={<p>Aucun résultat enregistré.</p>}>
                  {(result) => <ResultStatus result={result()} now={props.now} />}
                </Show>
                <CurrentActivity step={row.current_activity} now={props.now} />
                <EventDetails row={row} now={props.now} />
                <Show when={row.review}>
                  {(review) => (
                    <details>
                      <summary class="disclosure">Commit de la PR</summary>
                      <code>{review().commit}</code>
                    </details>
                  )}
                </Show>
              </article>
            )}
          </For>
        </div>
      </section>
    </>
  );
}

export default function App() {
  const [state, setState] = createStore({ snapshot: null });
  const [connection, setConnection] = createSignal('loading');
  const [now, setNow] = createSignal(Date.now());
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
    if (result.aborted || seq !== detailSeq || selected() !== identifier) {
      return;
    }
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
    const disconnect = connectDashboard({
      update: (next) => {
        batch(() => {
          setState('snapshot', reconcile(next, { key: 'issue_id' }));
          setNow(Date.now());
        });
        const active = selected();
        if (active) {
          void refreshDetail(active);
        }
      },
      status: setConnection,
    });
    const timer = setInterval(() => setNow(Date.now()), 1000);
    onCleanup(() => {
      clearInterval(timer);
      detailAbort?.abort();
      disconnect();
    });
  });

  return (
    <main>
      <header class="page-header">
        <div>
          <p class="product">MELOETTA</p>
          <h1>Tableau de bord</h1>
        </div>
        <span class="connection" data-connection={connection()} role="status">
          <span class="connection-dot" aria-hidden="true" />
          {connectionLabels[connection()]}
        </span>
      </header>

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
    </main>
  );
}
