import { For, Show, createMemo, createSignal } from 'solid-js';
import Metrics from './Metrics.jsx';
import { number, plural } from './format.js';
import { gitFileStatuses } from './labels.js';
import {
  ActivityHeading, AttemptStatus, CiStatus, CurrentActivity, ResultStatus, ResumeStatus, RetryStatus, Timestamp,
} from './TicketStatus.jsx';

function linkedNumber(url, kind) {
  const match = String(url ?? '').match(new RegExp(`/${kind}/(\\d+)`));
  return match ? ` #${match[1]}` : '';
}

function ciLinkLabel(status) {
  if (status === 'success') return 'CI réussie';
  if (status === 'pending') return 'CI en cours';
  if (status === 'failed') return 'CI échec';
  return 'CI';
}

function GitStat(props) {
  const additions = () => props.file.additions ?? 0;
  const deletions = () => props.file.deletions ?? 0;
  const total = () => additions() + deletions();
  return (
    <Show when={props.file.additions != null || props.file.deletions != null}>
      <span class="git-stat">
        <span class="split-bar git-bar" aria-hidden="true">
          <Show when={total() > 0}>
            <span class="git-additions" style={{ width: `${additions() / total() * 100}%` }} />
            <span class="git-deletions" />
          </Show>
        </span>
        <span class="git-add">+{number.format(additions())}</span>
        <span class="git-del">-{number.format(deletions())}</span>
      </span>
    </Show>
  );
}

export function isRetryable(detail) {
  if (!detail || detail.running) return false;
  if (typeof detail.retryable === 'boolean') return detail.retryable;
  return Boolean(detail.retry)
    || detail.last_result?.event === 'failed'
    || detail.last_result?.event === 'local_handoff';
}

export function retryErrorMessage(result) {
  switch (result?.code) {
    case 'issue_already_running':
      return 'Une tentative est déjà en cours pour ce ticket.';
    case 'issue_not_found':
      return 'Ce ticket n’est plus présent dans l’état en mémoire.';
    case 'issue_not_retryable':
      return 'Ce ticket n’est pas dans un état relançable.';
    case 'forbidden_origin':
      return 'Requête refusée : origine non autorisée.';
    case 'orchestrator_unavailable':
      return 'L’orchestrateur est indisponible.';
    case 'network_error':
      return 'Impossible de joindre le serveur local.';
    default:
      return result?.message || 'Impossible de relancer le ticket.';
  }
}

export function createRetryController({
  getSelected,
  getRetryState,
  setRetryState,
  requestRetry,
  refreshDetail,
}) {
  return async function triggerRetry(identifier) {
    const current = getRetryState();
    if (current.status === 'submitting' && current.identifier === identifier) {
      return null;
    }
    setRetryState({
      identifier,
      status: 'submitting',
      message: 'Relance en cours…',
    });
    const result = await requestRetry(identifier);
    if (getSelected() !== identifier) {
      return result;
    }
    if (result.ok) {
      setRetryState({
        identifier,
        status: 'success',
        message: 'Relance demandée. Vérification au prochain cycle.',
      });
      refreshDetail?.(identifier);
    } else {
      setRetryState({
        identifier,
        status: 'error',
        message: retryErrorMessage(result),
      });
      if (result.status === 409 || result.status === 404) {
        refreshDetail?.(identifier);
      }
    }
    return result;
  };
}

export default function TicketDetail(props) {
  const timeline = createMemo(() => [...(props.detail?.activity ?? [])].reverse());
  const [expandedTicket, setExpandedTicket] = createSignal(null);
  const expanded = () => expandedTicket() === props.identifier;
  const previewSize = 6;
  const ci = () => props.detail?.review?.ci;
  const canRetry = () => isRetryable(props.detail);
  const activeRetryState = () => {
    const state = props.retryState;
    if (!state || state.status === 'idle') return null;
    if (
      state.identifier
      && props.detail?.issue_identifier
      && state.identifier !== props.detail.issue_identifier
    ) {
      return null;
    }
    return state;
  };
  const isSubmitting = () => activeRetryState()?.status === 'submitting';
  const retryTone = () => {
    const status = activeRetryState()?.status;
    if (status === 'success') return 'success';
    if (status === 'error') return 'failure';
    return 'info';
  };

  return (
    <aside class="detail-panel" aria-labelledby="ticket-detail-heading">
      <div class="detail-header">
        <div>
          <span class="detail-kicker">{'DÉTAIL TICKET // '}</span>
          <h2 id="ticket-detail-heading">{props.detail?.issue_identifier ?? props.identifier}</h2>
          <Show when={props.detail?.running?.state}>
            <span class="badge" data-tone="info">{props.detail.running.state}</span>
          </Show>
          <Show when={props.detail?.issue_title}>
            <p class="detail-title">{props.detail.issue_title}</p>
          </Show>
        </div>
        <button
          type="button"
          class="detail-close"
          autofocus
          onClick={() => props.onClose?.()}
          aria-label="Fermer le détail du ticket"
        >
          Fermer <kbd>[Esc]</kbd>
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
              <h3 id="detail-links">Liens et actions</h3>
              <div class="detail-links">
                <div class="detail-links-main">
                  <Show when={detail().issue_url}>
                    <a href={detail().issue_url}>Issue{linkedNumber(detail().issue_url, 'issues')} ↗</a>
                  </Show>
                  <Show when={detail().review}>
                    <a class="pr-link" href={detail().review.pull_url}>PR{linkedNumber(detail().review.pull_url, 'pull')} ↗</a>
                  </Show>
                  <Show when={ci()?.run_url}>
                    <a href={ci().run_url} data-ci={ci().status}>{ciLinkLabel(ci().status)} ↗</a>
                  </Show>
                </div>
                <Show when={canRetry()}>
                  <button
                    type="button"
                    class="retry-button"
                    disabled={isSubmitting()}
                    aria-busy={isSubmitting() ? 'true' : undefined}
                    onClick={() => props.onRetry?.(detail().issue_identifier)}
                  >
                    {isSubmitting() ? 'Relance en cours…' : 'Relancer'}
                  </button>
                </Show>
              </div>
              <CiStatus review={detail().review} now={props.now} />
              <Show when={detail().review?.commit}>
                <p class="metadata">Commit de la PR <code>{detail().review.commit}</code></p>
              </Show>
            </section>

            <section aria-labelledby="detail-status">
              <h3 id="detail-status">État courant</h3>
              <Show when={detail().running}>
                {(running) => (
                  <>
                    <AttemptStatus row={running()} detail />
                    <p class="metadata">Début <Timestamp value={running().started_at} now={props.now} /></p>
                    <Show when={props.snapshot}>
                      <Metrics snapshot={props.snapshot} now={props.now} live={props.live} attempt={running()} />
                    </Show>
                    <ResumeStatus row={running()} now={props.now} />
                  </>
                )}
              </Show>
              <Show when={detail().retry}>
                {(retry) => <RetryStatus row={retry()} now={props.now} />}
              </Show>
              <CurrentActivity step={detail().current_activity} now={props.now} />
              <Show when={detail().last_result}>
                {(result) => <ResultStatus prefix="Dernier résultat" result={result()} now={props.now} />}
              </Show>
              <Show when={detail().last_error}>
                {(error) => <p class="activity-summary"><strong>Détail de l’erreur</strong> {error()}</p>}
              </Show>
              <Show when={!detail().running && !detail().retry && !detail().last_result}>
                <p class="empty-inline">Aucune tentative active ou relance planifiée.</p>
              </Show>
              <Show when={activeRetryState()?.message}>
                {(message) => (
                  <p
                    class="retry-feedback"
                    data-tone={retryTone()}
                    role={activeRetryState()?.status === 'error' ? 'alert' : 'status'}
                    aria-live="polite"
                  >
                    {message()}
                  </p>
                )}
              </Show>
            </section>

            <section aria-labelledby="detail-summary">
              <h3 id="detail-summary">Dernier compte rendu de tour</h3>
              <Show
                when={detail().last_turn_summary}
                fallback={<p class="empty-inline">Aucun compte rendu de fin de tour enregistré.</p>}
              >
                {(summary) => <pre class="turn-summary">{summary()}</pre>}
              </Show>
            </section>

            <section aria-labelledby="detail-git">
              <header class="panel-heading git-heading">
                <h3 id="detail-git">Aperçu Git (copie isolée)</h3>
                <Show when={detail().git}>
                  {(git) => (
                    <p class="git-meta">
                      <span>{git().branch ?? 'HEAD détaché'}</span>
                      <Show when={git().head_short_sha}>
                        {' · '}HEAD <code title={git().head_sha}>{git().head_short_sha}</code>
                      </Show>
                      <Show when={git().base_ref}>
                        {' · '}base <code>{git().base_ref}</code>
                      </Show>
                      <Show when={git().commits_ahead_total != null}>
                        {' '}(+{number.format(git().commits_ahead_total)} {git().commits_ahead_total > 1 ? 'commits' : 'commit'})
                      </Show>
                    </p>
                  )}
                </Show>
              </header>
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
                    <details>
                      <summary>Commits locaux en avance <span class="section-count">{number.format(git().commits_ahead_total)}</span>
                      </summary>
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
                          <p class="metadata">
                            {git().commits_ahead.length === 1
                              ? 'Affichage du commit le plus récent'
                              : `Affichage des ${plural(git().commits_ahead.length, 'commit')} les plus récents`}
                            {' sur '}{number.format(git().commits_ahead_total)}.
                          </p>
                        </Show>
                      </Show>

                    </details>
                    <h4 class="sr-only">
                      Fichiers touchés <span class="section-count">{number.format(git().files_total)}</span>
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
                              <code>{file.path}</code>
                              <GitStat file={file} />
                            </li>
                          )}
                        </For>
                      </ul>
                      <Show when={git().files_total > git().files.length}>
                        <p class="metadata">
                          Affichage de {plural(git().files.length, 'fichier')} sur {number.format(git().files_total)}.
                        </p>
                      </Show>
                    </Show>
                  </div>
                )}
              </Show>
            </section>

            <section aria-labelledby="detail-timeline">
              <h3 id="detail-timeline">
                Timeline d’activité <span class="section-count">{number.format(timeline().length)} / 50</span>
              </h3>
              <Show
                when={timeline().length > 0}
                fallback={<p class="empty-inline">Aucune activité enregistrée.</p>}
              >
                <ol class="timeline" id="activity-steps">
                  <For each={expanded() ? timeline() : timeline().slice(0, previewSize)}>
                    {(step) => (
                      <li data-kind={step.kind} data-status={step.status ?? ''}>
                        <ActivityHeading step={step} now={props.now} />
                        <p class="activity-summary">{step.kind === 'command' ? '$ ' : step.kind === 'tool' ? '> ' : ''}{step.summary}</p>
                      </li>
                    )}
                  </For>
                </ol>
                <div class="pager timeline-foot">
                  <span>{timeline().length} / 50 étapes en mémoire</span>
                  <Show when={timeline().length > previewSize}>
                    <button
                      type="button"
                      aria-controls="activity-steps"
                      aria-expanded={expanded()}
                      onClick={() => setExpandedTicket(expanded() ? null : props.identifier)}
                    >
                      {expanded() ? 'Réduire' : 'Afficher tout →'}
                    </button>
                  </Show>
                </div>
              </Show>
            </section>
          </div>
        )}
      </Show>
    </aside>
  );
}
