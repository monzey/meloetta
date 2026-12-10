<script>
  import { Collapsible } from '@ark-ui/svelte/collapsible';
  import { onMount } from 'svelte';
  import { connectDashboard } from './live.js';

  let snapshot = $state(null);
  let connection = $state('loading');
  let now = $state(Date.now());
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

  onMount(() => {
    const disconnect = connectDashboard({
      update: (next) => {
        snapshot = next;
        now = Date.now();
      },
      status: (next) => (connection = next),
    });
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => {
      clearInterval(timer);
      disconnect();
    };
  });

  let elapsed = $derived(snapshot
    ? snapshot.codex_totals.seconds_running + (connection === 'live' &&
      snapshot.running.some((row) => row.agent_kind === 'codex')
      ? Math.max(0, now - Date.parse(snapshot.generated_at)) / 1000
      : 0)
    : 0);
</script>

{#snippet timestamp(value)}
  <time datetime={value}>{date.format(new Date(value))}</time>
{/snippet}

{#snippet ticket(row)}
  <div class="ticket-heading">
    <h3>
      {#if row.issue_url}
        <a href={row.issue_url}>{row.issue_identifier}</a>
      {:else}
        {row.issue_identifier}
      {/if}
    </h3>
    {#if row.review}
      <a href={row.review.pull_url} aria-label={`PR de ${row.issue_identifier}`}>PR</a>
    {/if}
  </div>
{/snippet}

{#snippet details(row, reasonAlreadyShown = false)}
  <p class="event">
    {labels[row.last_event.event]} · {@render timestamp(row.last_event.at)}
    {#if row.last_event.reason && !reasonAlreadyShown} · {reason(row.last_event.reason)}{/if}
  </p>
  <p class="ci" data-ci={row.review?.ci?.status ?? 'unknown'}>
    {row.review?.ci?.status === 'pending' && !row.review.ci.run_url
      ? 'En attente du run CI' : ciLabels[row.review?.ci?.status ?? 'unknown']}
    {#if row.review?.ci} · {@render timestamp(row.review.ci.observed_at)}{/if}
    {#if row.review?.ci?.run_url} · <a href={row.review.ci.run_url}>Run GitHub Actions</a>{/if}
    {#if row.review?.awaiting_review} · En attente de remise en revue{/if}
  </p>
{/snippet}

<main>
  <header class="page-header">
    <div>
      <p class="product">MELOETTA</p>
      <h1>Tableau de bord</h1>
    </div>
    <span class="connection" class:live={connection === 'live'} role="status">
      {connectionLabels[connection]}
    </span>
  </header>

  {#if snapshot}
    <dl class="metrics" aria-label="Métriques Codex">
      <div><dt>Tokens d’entrée</dt><dd>{number.format(snapshot.codex_totals.input_tokens)}</dd></div>
      <div><dt>Tokens de sortie</dt><dd>{number.format(snapshot.codex_totals.output_tokens)}</dd></div>
      <div><dt>Total de tokens</dt><dd>{number.format(snapshot.codex_totals.total_tokens)}</dd></div>
      <div><dt>Durée cumulée</dt><dd>{seconds(elapsed)}</dd></div>
    </dl>

    <div class="queues">
      <section aria-labelledby="running">
        <h2 id="running">Tentatives actives <span>{snapshot.counts.running}</span></h2>
        {#each snapshot.running as row (row.issue_id)}
          <article>
            {@render ticket(row)}
            <p>{row.phase === 'stopping' ? 'Arrêt en cours' : row.phase === 'handing_off'
              ? 'Remise en revue' : 'En cours'} · {row.agent_kind === 'antigravity'
                ? 'Antigravity · métriques Codex indisponibles' : 'Codex'} · {row.turn_count} tour(s)</p>
            {#if row.resume_reason}
              <p>{agents[row.resumed_from]} · {reason(row.resume_reason)}
                {#if row.quota_retry_at} · Nouvelle vérification le {@render timestamp(row.quota_retry_at)}{/if}
              </p>
            {/if}
            {@render details(row)}
          </article>
        {:else}
          <p class="empty">Aucune tentative active.</p>
        {/each}
      </section>
      <section aria-labelledby="retrying">
        <h2 id="retrying">Relances <span>{snapshot.counts.retrying}</span></h2>
        {#each snapshot.retrying as row (row.issue_id)}
          {@const checkingCi = row.reason === 'ci_waiting' || row.reason === 'ci_check_unavailable'}
          <article>
            {@render ticket(row)}
            <p>{checkingCi ? reason(row.reason) : `Tentative ${row.attempt}`} · Dans {seconds(Math.ceil((Date.parse(row.due_at) - now) / 1000))}
              · {@render timestamp(row.due_at)}</p>
            {#if !checkingCi}<p>{reason(row.reason)}{#if row.agent_kind} · {agents[row.agent_kind]}{/if}</p>{/if}
            {@render details(row, row.reason === row.last_event.reason)}
          </article>
        {:else}
          <p class="empty">Aucune relance planifiée.</p>
        {/each}
      </section>
    </div>

    <section aria-labelledby="results">
      <h2 id="results">Derniers résultats</h2>
      <div class="results">
        {#each snapshot.issues as row (row.issue_id)}
          <article>
            {@render ticket(row)}
            {#if row.last_result}
              <p class="result" data-result={row.last_result.event}>
                {labels[row.last_result.event]} · {@render timestamp(row.last_result.at)}
                {#if row.last_result.reason} · {reason(row.last_result.reason)}{/if}
              </p>
            {:else}
              <p>Aucun résultat enregistré.</p>
            {/if}
            {@render details(row)}
            {#if row.review}
              <Collapsible.Root>
                <Collapsible.Trigger class="disclosure">Commit de la PR</Collapsible.Trigger>
                <Collapsible.Content><code>{row.review.commit}</code></Collapsible.Content>
              </Collapsible.Root>
            {/if}
          </article>
        {:else}
          <p class="empty">Aucun ticket traité.</p>
        {/each}
      </div>
    </section>
  {:else}
    <p class="empty">{connection === 'loading' ? 'Chargement de l’état…' : 'État indisponible.'}</p>
  {/if}
</main>
