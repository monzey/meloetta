<script>
  let { snapshot, now, live, attempt = null } = $props();

  const number = new Intl.NumberFormat('fr');
  const agents = { codex: 'Codex', antigravity: 'Antigravity' };
  const elapsed = $derived(live ? Math.max(0, now - Date.parse(snapshot.generated_at)) / 1000 : 0);

  function seconds(value) {
    return `${number.format(Math.floor(value))} s`;
  }

  function tokens(value) {
    return value == null ? '—' : number.format(value);
  }
</script>

{#snippet counters(usage)}
  <div><dt>Tokens d’entrée</dt><dd>{tokens(usage.input_tokens)}</dd></div>
  <div><dt>Tokens de sortie</dt><dd>{tokens(usage.output_tokens)}</dd></div>
  <div><dt>Total de tokens</dt><dd>{tokens(usage.total_tokens)}</dd></div>
{/snippet}

{#snippet totals(usage, duration, label)}
  <dl class="metrics" aria-label={label}>
    {@render counters(usage)}
    <div><dt>Durée cumulée</dt><dd>{seconds(duration)}</dd></div>
  </dl>
{/snippet}

{#if attempt}
  <dl class="attempt-metrics">
    <div><dt>Durée de la tentative</dt><dd>{seconds(attempt.seconds_running + elapsed)}</dd></div>
    {#if attempt.tokens}{@render counters(attempt.tokens)}{/if}
  </dl>
  {#if !attempt.tokens}<p>Aucun compteur de tokens reçu.</p>{/if}
{:else}
  {@render totals(snapshot.agent_totals,
    snapshot.agent_totals.seconds_running + elapsed * snapshot.running.length, 'Métriques globales')}
  {#if Object.keys(snapshot.metrics_by_agent).length}
    <section aria-labelledby="metrics-by-agent">
      <h2 id="metrics-by-agent">Métriques par agent</h2>
      {#each Object.entries(snapshot.metrics_by_agent) as [kind, usage] (kind)}
        {@const name = agents[kind] ?? kind}
        {@const activeCount = snapshot.running.filter((row) => row.agent_kind === kind).length}
        <h3>{name}</h3>
        {@render totals(usage, usage.seconds_running + elapsed * activeCount, name)}
      {/each}
    </section>
  {/if}
{/if}
