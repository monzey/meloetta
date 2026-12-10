import { For, Show, batch, createMemo, createSignal, onCleanup, onMount } from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { connectDashboard } from './live.js';

const number = new Intl.NumberFormat('fr');
const date = new Intl.DateTimeFormat('fr', { dateStyle: 'medium', timeStyle: 'medium' });

const connectionLabels = {
  loading: 'Connexion…',
  live: 'En direct',
  reconnecting: 'Connexion interrompue · reconnexion…',
};
const labels = {
  attempt_launched: 'Tentative lancée',
  attempt_stalled: 'Tentative bloquée',
  turn_started: 'Tour démarré',
  turn_completed: 'Tour terminé',
  agent_activity: 'Activité Antigravity',
  metrics_updated: 'Métriques mises à jour',
  retry_scheduled: 'Relance planifiée',
  retry_withdrawn: 'Relance annulée',
  ticket_updated: 'Ticket mis à jour',
  pull_request_observed: 'PR observée',
  ci_observed: 'CI observée',
  handoff_started: 'Remise en revue en cours',
  handoff_pending: 'Remise en revue en attente',
  refresh_failed: 'Lecture du ticket impossible',
  withdrawn: 'Ticket retiré',
  completed: 'Tentative terminée',
  local_handoff: 'Copie remise à l’opérateur',
  published: 'PR publiée',
  ci_waiting: 'Suivi de la CI',
  review_ready: 'PR prête pour revue',
  retryable_failure: 'Échec avec relance',
  failed: 'Échec définitif',
  cancelled: 'Tentative annulée',
  agent_quota_exhausted: 'Quota épuisé',
  publication_pending: 'Publication en attente',
};
const reasons = {
  continuation: 'Poursuite du ticket',
  agent_stalled: 'L’agent ne répond plus',
  agent_turn_failed: 'Le tour Codex a échoué',
  agent_turn_timeout: 'Délai du tour Codex dépassé',
  agent_command_unavailable: 'Commande Codex indisponible',
  antigravity_executable_unavailable: 'Exécutable Antigravity indisponible',
  antigravity_authentication_required: 'Authentification Antigravity requise',
  antigravity_permission_denied: 'Action refusée par Antigravity',
  antigravity_waiting_for_input: 'Antigravity attend une intervention',
  antigravity_turn_timeout: 'Délai de la tentative Antigravity dépassé',
  antigravity_tool_failed: 'Échec d’un outil Antigravity',
  antigravity_diagnostic_error: 'Erreur dans les diagnostics Antigravity',
  antigravity_missing_result: 'Résultat Antigravity manquant',
  antigravity_result_failed: 'Échec signalé par Antigravity',
  antigravity_exit_failed: 'Le processus Antigravity a échoué',
  antigravity_publication_channel_unavailable: 'Canal de publication Antigravity indisponible',
  antigravity_publication_pending: 'Publication Antigravity en attente',
  workspace_handoff_failed: 'Enregistrement de la remise locale impossible',
  issue_refresh_failed: 'Lecture du ticket impossible',
  review_handoff_pending: 'Remise en revue en attente',
  ci_waiting: 'Prochain contrôle de la CI',
  ci_check_unavailable: 'Contrôle de la CI à réessayer',
  ci_failed: 'Échec de la CI',
  review_publication_changed: 'Publication modifiée',
  review_configuration_changed: 'Configuration de revue modifiée',
  review_pull_blocked: 'PR indisponible pour la revue',
  review_feedback_failed: 'Lecture des retours de revue impossible',
  slot_unavailable: 'Le créneau d’exécution est occupé',
  workspace_preparation_failed: 'Préparation de la copie de travail impossible',
  workspace_cleanup_failed: 'Nettoyage de la copie de travail impossible',
  prompt_render_failed: 'Construction du prompt impossible',
  ticket_no_longer_eligible: 'Le ticket ne remplit plus les conditions de routage',
  agent_quota_exhausted: 'Quota épuisé',
  agent_quota_wait: 'En attente de la disponibilité d’un agent',
  publication_agent_required: 'La copie est prête pour la publication',
  publication_agent_unavailable: 'Aucun agent configuré ne peut publier',
};
const agents = { codex: 'Codex', antigravity: 'Antigravity' };
const ciLabels = {
  unknown: 'CI inconnue',
  pending: 'CI en cours',
  success: 'CI réussie',
  failed: 'CI en échec',
};

function seconds(value) {
  return `${number.format(Math.max(0, Math.floor(value)))} s`;
}

function reason(code) {
  return reasons[code] ?? code.replaceAll('_', ' ');
}

function Timestamp(props) {
  return <time datetime={props.value}>{date.format(new Date(props.value))}</time>;
}

function Ticket(props) {
  return (
    <div class="ticket-heading">
      <h3>
        <Show when={props.row.issue_url} fallback={props.row.issue_identifier}>
          <a href={props.row.issue_url}>{props.row.issue_identifier}</a>
        </Show>
      </h3>
      <Show when={props.row.review}>
        <a href={props.row.review.pull_url} aria-label={`PR de ${props.row.issue_identifier}`}>PR</a>
      </Show>
    </div>
  );
}

function EventDetails(props) {
  const event = () => props.row.last_event;
  const ci = () => props.row.review?.ci;
  const status = () => ci()?.status ?? 'unknown';

  return (
    <>
      <p class="event">
        {labels[event().event]} · <Timestamp value={event().at} />
        <Show when={event().reason && !props.reasonAlreadyShown}> · {reason(event().reason)}</Show>
      </p>
      <p class="ci" data-ci={status()}>
        {status() === 'pending' && !ci().run_url ? 'En attente du run CI' : ciLabels[status()]}
        <Show when={ci()}> · <Timestamp value={ci().observed_at} /></Show>
        <Show when={ci()?.run_url}> · <a href={ci().run_url}>Run GitHub Actions</a></Show>
        <Show when={props.row.review?.awaiting_review}> · En attente de remise en revue</Show>
      </p>
    </>
  );
}

export default function App() {
  const [state, setState] = createStore({ snapshot: null });
  const [connection, setConnection] = createSignal('loading');
  const [now, setNow] = createSignal(Date.now());

  onMount(() => {
    const disconnect = connectDashboard({
      update: (next) => batch(() => {
        setState('snapshot', reconcile(next, { key: 'issue_id' }));
        setNow(Date.now());
      }),
      status: setConnection,
    });
    const timer = setInterval(() => setNow(Date.now()), 1000);
    onCleanup(() => {
      clearInterval(timer);
      disconnect();
    });
  });

  const elapsed = createMemo(() => {
    const snapshot = state.snapshot;
    if (!snapshot) return 0;
    const running = snapshot.codex_totals.seconds_running;
    if (connection() !== 'live' || !snapshot.running.some((row) => row.agent_kind === 'codex')) {
      return running;
    }
    return running + Math.max(0, now() - Date.parse(snapshot.generated_at)) / 1000;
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
          <>
            <dl class="metrics" aria-label="Métriques Codex">
              <div><dt>Tokens d’entrée</dt><dd>{number.format(snapshot().codex_totals.input_tokens)}</dd></div>
              <div><dt>Tokens de sortie</dt><dd>{number.format(snapshot().codex_totals.output_tokens)}</dd></div>
              <div><dt>Total de tokens</dt><dd>{number.format(snapshot().codex_totals.total_tokens)}</dd></div>
              <div><dt>Durée cumulée</dt><dd>{seconds(elapsed())}</dd></div>
            </dl>

            <div class="queues">
              <section aria-labelledby="running">
                <h2 id="running">Tentatives actives <span>{snapshot().counts.running}</span></h2>
                <For each={snapshot().running} fallback={<p class="empty">Aucune tentative active.</p>}>
                  {(row) => (
                    <article>
                      <Ticket row={row} />
                      <p>
                        {row.phase === 'stopping' ? 'Arrêt en cours' : row.phase === 'handing_off'
                          ? 'Remise en revue' : 'En cours'}
                        {' · '}{row.agent_kind === 'antigravity'
                          ? 'Antigravity · métriques Codex indisponibles' : 'Codex'}
                        {' · '}{row.turn_count} tour(s)
                      </p>
                      <Show when={row.resume_reason}>
                        <p>
                          {agents[row.resumed_from]} · {reason(row.resume_reason)}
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
                <h2 id="retrying">Relances <span>{snapshot().counts.retrying}</span></h2>
                <For each={snapshot().retrying} fallback={<p class="empty">Aucune relance planifiée.</p>}>
                  {(row) => {
                    const checkingCi = () => row.reason === 'ci_waiting' || row.reason === 'ci_check_unavailable';
                    return (
                      <article>
                        <Ticket row={row} />
                        <p>
                          {checkingCi() ? reason(row.reason) : `Tentative ${row.attempt}`}
                          {' · Dans '}{seconds(Math.ceil((Date.parse(row.due_at) - now()) / 1000))}
                          {' · '}<Timestamp value={row.due_at} />
                        </p>
                        <Show when={!checkingCi()}>
                          <p>{reason(row.reason)}<Show when={row.agent_kind}> · {agents[row.agent_kind]}</Show></p>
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
                <For each={snapshot().issues} fallback={<p class="empty">Aucun ticket traité.</p>}>
                  {(row) => (
                    <article>
                      <Ticket row={row} />
                      <Show when={row.last_result} fallback={<p>Aucun résultat enregistré.</p>}>
                        {(result) => (
                          <p class="result" data-result={result().event}>
                            {labels[result().event]} · <Timestamp value={result().at} />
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
        )}
      </Show>
    </main>
  );
}
