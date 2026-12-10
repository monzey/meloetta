import { For, Show, createMemo } from 'solid-js';
import Metrics from './Metrics.jsx';
import {
  activityKinds,
  activityStatuses,
  agents,
  ciLabels,
  date,
  gitFileStatuses,
  labels,
  reason,
  seconds,
} from './labels.js';

function Timestamp(props) {
  return <time datetime={props.value}>{date.format(new Date(props.value))}</time>;
}

export default function TicketDetail(props) {
  const timeline = createMemo(() => [...(props.detail?.activity ?? [])].reverse());
  const ci = () => props.detail?.review?.ci;
  const ciStatus = () => ci()?.status ?? 'unknown';

  return (
    <aside class="detail-panel" aria-labelledby="ticket-detail-heading">
      <div class="detail-header">
        <div>
          <p class="detail-kicker">Détail du ticket</p>
          <h2 id="ticket-detail-heading">
            <Show when={props.detail?.issue_url} fallback={props.detail?.issue_identifier ?? props.identifier}>
              <a href={props.detail.issue_url}>{props.detail.issue_identifier}</a>
            </Show>
            <Show when={props.detail?.issue_title}>
              <span class="detail-title"> — {props.detail.issue_title}</span>
            </Show>
          </h2>
        </div>
        <button
          type="button"
          class="detail-close"
          onClick={() => props.onClose?.()}
          aria-label="Fermer le détail du ticket"
        >
          Fermer
        </button>
      </div>

      <Show when={props.status === 'loading' && !props.detail}>
        <p class="empty-inline">Chargement du détail…</p>
      </Show>
      <Show when={props.status === 'not_found'}>
        <p class="empty-inline">Ce ticket n’est plus présent dans l’état en mémoire.</p>
      </Show>
      <Show when={props.status === 'error' && !props.detail}>
        <p class="empty-inline">Impossible de charger le détail du ticket.</p>
      </Show>

      <Show when={props.detail}>
        {(detail) => (
          <div class="detail-sections">
            <section aria-labelledby="detail-links">
              <h3 id="detail-links">Suivi et liens</h3>
              <div class="detail-links">
                <Show when={detail().issue_url}>
                  <a href={detail().issue_url}>Ticket GitHub</a>
                </Show>
                <Show when={detail().review}>
                  <a href={detail().review.pull_url}>Pull Request</a>
                </Show>
                <Show when={ci()?.run_url}>
                  <a href={ci().run_url}>Run GitHub Actions</a>
                </Show>
              </div>
              <p class="ci" data-ci={ciStatus()}>
                {ciStatus() === 'pending' && !ci()?.run_url ? 'En attente du run CI' : ciLabels[ciStatus()]}
                <Show when={ci()}> · <Timestamp value={ci().observed_at} /></Show>
                <Show when={detail().review?.awaiting_review}> · En attente de remise en revue</Show>
              </p>
              <Show when={detail().review?.commit}>
                <p class="event">Commit PR : <code>{detail().review.commit}</code></p>
              </Show>
            </section>

            <section aria-labelledby="detail-status">
              <h3 id="detail-status">État courant</h3>
              <Show when={detail().running}>
                {(running) => (
                  <>
                    <p>
                      {running().phase === 'stopping' ? 'Arrêt en cours' : running().phase === 'handing_off'
                        ? 'Remise en revue' : 'En cours'}
                      {' · '}{agents[running().agent_kind] ?? running().agent_kind}
                      {' · '}{running().turn_count} tour(s)
                      {' · '}Démarrée le <Timestamp value={running().started_at} />
                    </p>
                    <Show when={props.snapshot}>
                      <Metrics snapshot={props.snapshot} now={props.now} live={props.live} attempt={running()} />
                    </Show>
                    <Show when={running().resume_reason}>
                      <p>
                        {agents[running().resumed_from] ?? running().resumed_from} · {reason(running().resume_reason)}
                        <Show when={running().quota_retry_at}>
                          {' · Nouvelle vérification le '}<Timestamp value={running().quota_retry_at} />
                        </Show>
                      </p>
                    </Show>
                  </>
                )}
              </Show>
              <Show when={detail().retry}>
                {(retry) => (
                  <p>
                    Relance (tentative {retry().attempt}) · {reason(retry().reason)}
                    <Show when={retry().agent_kind}> · {agents[retry().agent_kind] ?? retry().agent_kind}</Show>
                    {' · Dans '}{seconds(Math.ceil((Date.parse(retry().due_at) - props.now) / 1000))}
                    {' · '}<Timestamp value={retry().due_at} />
                  </p>
                )}
              </Show>
              <Show when={detail().last_result}>
                {(result) => (
                  <p class="result" data-result={result().event}>
                    Dernier résultat : {labels[result().event] ?? result().event} · <Timestamp value={result().at} />
                    <Show when={result().reason}> · {reason(result().reason)}</Show>
                  </p>
                )}
              </Show>
              <Show when={!detail().running && !detail().retry && !detail().last_result}>
                <p class="empty-inline">Aucune tentative active ou relance planifiée.</p>
              </Show>
            </section>

            <section aria-labelledby="detail-summary">
              <h3 id="detail-summary">Dernier compte rendu de fin de tour</h3>
              <Show
                when={detail().last_turn_summary}
                fallback={<p class="empty-inline">Aucun compte rendu de fin de tour enregistré.</p>}
              >
                {(summary) => <pre class="turn-summary">{summary()}</pre>}
              </Show>
            </section>

            <section aria-labelledby="detail-git">
              <h3 id="detail-git">Aperçu Git de la copie</h3>
              <Show
                when={detail().git}
                fallback={
                  <p class="empty-inline">
                    Copie de travail indisponible (non créée, en cours de préparation ou nettoyée).
                  </p>
                }
              >
                {(git) => (
                  <div class="git-overview">
                    <dl class="git-meta">
                      <div>
                        <dt>Branche</dt>
                        <dd>{git().branch ?? 'HEAD détaché'}</dd>
                      </div>
                      <div>
                        <dt>HEAD</dt>
                        <dd><code title={git().head_sha}>{git().head_short_sha}</code></dd>
                      </div>
                      <Show when={git().base_ref}>
                        <div>
                          <dt>Base</dt>
                          <dd><code>{git().base_ref}</code></dd>
                        </div>
                      </Show>
                    </dl>

                    <h4>
                      Commits locaux en avance <span>{git().commits_ahead_total}</span>
                    </h4>
                    <Show
                      when={git().commits_ahead.length > 0}
                      fallback={<p class="empty-inline">Aucun commit local en avance.</p>}
                    >
                      <ul class="git-commits">
                        <For each={git().commits_ahead}>
                          {(commit) => (
                            <li>
                              <code>{commit.sha}</code> <span>{commit.subject}</span>
                            </li>
                          )}
                        </For>
                      </ul>
                      <Show when={git().commits_ahead_total > git().commits_ahead.length}>
                        <p class="event">
                          Affichage des {git().commits_ahead.length} commits les plus récents sur {git().commits_ahead_total}.
                        </p>
                      </Show>
                    </Show>

                    <h4>
                      Fichiers touchés <span>{git().files_total}</span>
                    </h4>
                    <Show
                      when={git().files.length > 0}
                      fallback={<p class="empty-inline">Copie de travail propre.</p>}
                    >
                      <ul class="git-files">
                        <For each={git().files}>
                          {(file) => (
                            <li>
                              <span class="git-status" data-status={file.status}>
                                {gitFileStatuses[file.status] ?? file.status}
                              </span>
                              {' '}
                              <code>{file.path}</code>
                              <Show when={file.additions != null || file.deletions != null}>
                                <span class="git-stat">
                                  {' '}+{file.additions ?? 0} / -{file.deletions ?? 0}
                                </span>
                              </Show>
                            </li>
                          )}
                        </For>
                      </ul>
                      <Show when={git().files_total > git().files.length}>
                        <p class="event">
                          Affichage de {git().files.length} fichiers sur {git().files_total}.
                        </p>
                      </Show>
                    </Show>
                  </div>
                )}
              </Show>
            </section>

            <section aria-labelledby="detail-timeline">
              <h3 id="detail-timeline">Timeline d’activité <span>{timeline().length}</span></h3>
              <Show
                when={timeline().length > 0}
                fallback={<p class="empty-inline">Aucune activité enregistrée.</p>}
              >
                <ol class="timeline">
                  <For each={timeline()}>
                    {(step) => (
                      <li data-kind={step.kind} data-status={step.status ?? ''}>
                        <div class="timeline-head">
                          <span class="activity-kind">{activityKinds[step.kind] ?? step.kind}</span>
                          <Show when={step.status}>
                            {(status) => (
                              <span class="activity-status" data-status={status()}>
                                {activityStatuses[status()] ?? status()}
                              </span>
                            )}
                          </Show>
                          <Timestamp value={step.at} />
                        </div>
                        <p class="activity-summary">{step.summary}</p>
                      </li>
                    )}
                  </For>
                </ol>
              </Show>
            </section>
          </div>
        )}
      </Show>
    </aside>
  );
}
