import { For, Show, batch, createSignal, onCleanup, onMount } from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { connectDashboard, fetchIssueDetail } from './live.js';
import Metrics from './Metrics.jsx';
import TicketDetail from './TicketDetail.jsx';
import {
  activityKinds,
  activityStatuses,
  agents,
  ciLabels,
  connectionLabels,
  date,
  labels,
  reason,
  seconds,
} from './labels.js';

function Timestamp(props) {
  return <time datetime={props.value}>{date.format(new Date(props.value))}</time>;
}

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

function CurrentActivity(props) {
  return (
    <Show when={props.step}>
      {(step) => (
        <p class="current-activity" data-kind={step().kind} data-status={step().status ?? ''}>
          <span class="activity-kind">{activityKinds[step().kind] ?? step().kind}</span>
          {' · '}
          <span class="activity-summary">{step().summary}</span>
          <Show when={step().status}>
            {(status) => (
              <span class="activity-status" data-status={status()}>
                {' · '}{activityStatuses[status()] ?? status()}
              </span>
            )}
          </Show>
        </p>
      )}
    </Show>
  );
}

function EventDetails(props) {
  const event = () => props.row.last_event;
  const ci = () => props.row.review?.ci;
  const status = () => ci()?.status ?? 'unknown';

  return (
    <>
      <p class="event">
        {labels[event().event] ?? event().event} · <Timestamp value={event().at} />
        <Show when={event().reason && !props.reasonAlreadyShown}> · {reason(event().reason)}</Show>
      </p>
      <p class="ci" data-ci={status()}>
        {status() === 'pending' && !ci()?.run_url ? 'En attente du run CI' : ciLabels[status()]}
        <Show when={ci()}> · <Timestamp value={ci().observed_at} /></Show>
        <Show when={ci()?.run_url}> · <a href={ci().run_url}>Run GitHub Actions</a></Show>
        <Show when={props.row.review?.awaiting_review}> · En attente de remise en revue</Show>
      </p>
    </>
  );
}

export function SnapshotView(props) {
  return (
    <>
      <Metrics snapshot={props.snapshot} now={props.now} live={props.live} />

      <div class="queues">
        <section aria-labelledby="running">
          <h2 id="running">Tentatives actives <span>{props.snapshot.counts.running}</span></h2>
          <For each={props.snapshot.running} fallback={<p class="empty">Aucune tentative active.</p>}>
            {(row) => (
              <article>
                <Ticket row={row} selected={props.selected} onSelect={props.onSelect} />
                <p>
                  {row.phase === 'stopping' ? 'Arrêt en cours' : row.phase === 'handing_off'
                    ? 'Remise en revue' : 'En cours'}
                  {' · '}{agents[row.agent_kind] ?? row.agent_kind}
                  {' · '}{row.turn_count} tour(s)
                </p>
                <CurrentActivity step={row.current_activity} />
                <Metrics snapshot={props.snapshot} now={props.now} live={props.live} attempt={row} />
                <Show when={row.resume_reason}>
                  <p>
                    {agents[row.resumed_from] ?? row.resumed_from} · {reason(row.resume_reason)}
                    <Show when={row.quota_retry_at}>
                      {' · Nouvelle vérification le '}<Timestamp value={row.quota_retry_at} />
                    </Show>
                  </p>
                </Show>
                <EventDetails row={row} />
              </article>
            )}
          </For>
        </section>

        <section aria-labelledby="retrying">
          <h2 id="retrying">Relances <span>{props.snapshot.counts.retrying}</span></h2>
          <For each={props.snapshot.retrying} fallback={<p class="empty">Aucune relance planifiée.</p>}>
            {(row) => {
              const checkingCi = () => row.reason === 'ci_waiting' || row.reason === 'ci_check_unavailable';
              return (
                <article>
                  <Ticket row={row} selected={props.selected} onSelect={props.onSelect} />
                  <p>
                    {checkingCi() ? reason(row.reason) : `Tentative ${row.attempt}`}
                    {' · Dans '}{seconds(Math.ceil((Date.parse(row.due_at) - props.now) / 1000))}
                    {' · '}<Timestamp value={row.due_at} />
                  </p>
                  <Show when={!checkingCi()}>
                    <p>{reason(row.reason)}<Show when={row.agent_kind}> · {agents[row.agent_kind] ?? row.agent_kind}</Show></p>
                  </Show>
                  <EventDetails row={row} reasonAlreadyShown={row.reason === row.last_event.reason} />
                </article>
              );
            }}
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
                  {(result) => (
                    <p class="result" data-result={result().event}>
                      {labels[result().event] ?? result().event} · <Timestamp value={result().at} />
                      <Show when={result().reason}> · {reason(result().reason)}</Show>
                    </p>
                  )}
                </Show>
                <EventDetails row={row} />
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
  const [selected, setSelected] = createSignal(null);
  const [detail, setDetail] = createSignal(null);
  const [detailStatus, setDetailStatus] = createSignal('idle');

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

  function selectTicket(identifier) {
    if (selected() === identifier) {
      closeDetail();
      return;
    }
    setSelected(identifier);
    void refreshDetail(identifier, { reset: true });
  }

  function closeDetail() {
    detailAbort?.abort();
    detailSeq += 1;
    batch(() => {
      setSelected(null);
      setDetail(null);
      setDetailStatus('idle');
    });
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
    const onKeyDown = (event) => {
      if (event.key === 'Escape' && selected()) {
        closeDetail();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    const timer = setInterval(() => setNow(Date.now()), 1000);
    onCleanup(() => {
      clearInterval(timer);
      window.removeEventListener('keydown', onKeyDown);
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
        <span class="connection" classList={{ live: connection() === 'live' }} role="status">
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

      <Show when={selected()}>
        {(identifier) => (
          <div class="detail-overlay" onClick={(event) => { if (event.target === event.currentTarget) closeDetail(); }}>
            <TicketDetail
              identifier={identifier()}
              detail={detail()}
              status={detailStatus()}
              snapshot={state.snapshot}
              now={now()}
              live={connection() === 'live'}
              onClose={closeDetail}
            />
          </div>
        )}
      </Show>
    </main>
  );
}
