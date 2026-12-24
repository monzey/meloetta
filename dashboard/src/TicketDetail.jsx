import ConfirmButton from './ConfirmButton.jsx';
import { For, Show, createMemo, createSignal } from 'solid-js';
import Metrics from './Metrics.jsx';
import { duration, number, plural } from './format.js';
import { gitFileStatuses } from './labels.js';
import {
  ActivityHeading,
  AttemptStatus,
  CiStatus,
  CurrentActivity,
  ResultStatus,
  ResumeStatus,
  RetryStatus,
  Timestamp,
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
            <span class="git-additions" style={{ width: `${(additions() / total()) * 100}%` }} />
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
  return (
    Boolean(detail.retry) || detail.last_result?.event === 'failed' || detail.last_result?.event === 'local_handoff'
  );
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

export function createRetryController({ getSelected, getRetryState, setRetryState, requestRetry, refreshDetail }) {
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
  const [gitOpen, setGitOpen] = createSignal(false);
  const timeline = createMemo(() => [...(props.detail?.activity ?? [])].reverse().slice(0, 50));
  const [expandedTicket, setExpandedTicket] = createSignal(null);
  const expanded = () => expandedTicket() === props.identifier;
  const previewSize = 6;
  const ci = () => props.detail?.review?.ci;
  const canRetry = () => isRetryable(props.detail);
  const activeRetryState = () => {
    const state = props.retryState;
    if (!state || state.status === 'idle') return null;
    if (state.identifier && props.detail?.issue_identifier && state.identifier !== props.detail.issue_identifier) {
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
    <aside class="inspector-content" aria-labelledby="ticket-detail-heading">
      <header class="inspector-header">
        <div class="inspector-header-top">
          <div class="inspector-id-group">
            <span class="inspector-kicker">{'ISSUE // '}</span>
            <h2 class="ticket-id" id="ticket-detail-heading">
              {props.detail?.issue_identifier ?? props.identifier}
            </h2>
            <Show when={props.detail?.running?.state}>
              {(state) => (
                <span class="badge" data-tone="info">
                  {state()}
                </span>
              )}
            </Show>
          </div>
          <button type="button" class="btn mobile-close-btn" onClick={() => props.onClose?.()}>
            Fermer
          </button>
        </div>
        <p class="inspector-title">{props.detail?.issue_title}</p>
        <Show when={props.status === 'loading' && !props.detail}>
          <p class="empty-inline">Chargement du détail…</p>
        </Show>
        <Show when={props.status === 'not_found'}>
          <p class="empty-inline">Ce ticket n’est plus présent dans l’état en mémoire.</p>
        </Show>
        <Show when={props.status === 'error'}>
          <p class="empty-inline">Impossible d’actualiser le détail du ticket.</p>
        </Show>

        <Show when={props.detail}>
          {(detail) => (
            <div class="inspector-actions">
              <div class="ext-links">
                <Show when={detail().issue_url}>
                  <a target="_blank" rel="noopener noreferrer" class="ext-link" href={detail().issue_url}>
                    Issue{linkedNumber(detail().issue_url, 'issues')} ↗
                  </a>
                </Show>
                <Show when={detail().review}>
                  <a
                    target="_blank"
                    rel="noopener noreferrer"
                    class="ext-link"
                    data-kind="pr"
                    href={detail().review.pull_url}
                  >
                    PR{linkedNumber(detail().review.pull_url, 'pull')} ↗
                  </a>
                </Show>
                <Show when={ci()?.run_url}>
                  <a
                    target="_blank"
                    rel="noopener noreferrer"
                    class="ext-link"
                    href={ci().run_url}
                    data-ci={ci().status}
                  >
                    {ciLinkLabel(ci().status)} ↗
                  </a>
                </Show>
              </div>
              <Show when={canRetry()}>
                <ConfirmButton
                  class="btn retry-button btn-danger-ghost"
                  disabled={isSubmitting()}
                  pending={isSubmitting()}
                  question="Confirmer la relance ?"
                  onConfirm={() => props.onRetry?.(detail().issue_identifier)}
                >
                  {isSubmitting() ? 'Relance en cours…' : 'Relancer'}
                </ConfirmButton>
              </Show>
            </div>
          )}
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
      </header>
      <Show when={props.detail}>
        {(detail) => (
          <>
            <div class="inspector-tabs">
              <button type="button" class="inspector-tab" aria-pressed={!gitOpen()} onClick={() => setGitOpen(false)}>
                Activité &amp; État
              </button>
              <button type="button" class="inspector-tab" aria-pressed={gitOpen()} onClick={() => setGitOpen(true)}>
                Git ({detail().git?.files_total ?? 0})
              </button>
            </div>
            <div class="inspector-body" hidden={gitOpen()}>
              <Show when={detail().last_error}>
                {(error) => (
                  <p class="error-banner">
                    <strong>Détail de l’erreur</strong> {error()}
                  </p>
                )}
              </Show>
              <section class="detail-block" aria-labelledby="detail-status">
                <h3 id="detail-status">État de la prise en charge</h3>
                <CiStatus review={detail().review} now={props.now} />
                <Show when={detail().review?.commit}>
                  <p class="metadata">
                    Commit de la PR <code>{detail().review.commit}</code>
                  </p>
                </Show>
                <Show when={detail().running}>
                  {(running) => (
                    <>
                      <AttemptStatus row={running()} detail />
                      <p class="metadata">
                        Début <Timestamp value={running().started_at} now={props.now} />
                      </p>
                      <Show when={props.snapshot}>
                        <Metrics snapshot={props.snapshot} now={props.now} live={props.live} attempt={running()} />
                      </Show>
                      <ResumeStatus row={running()} now={props.now} />
                    </>
                  )}
                </Show>
                <Show when={detail().retry}>{(retry) => <RetryStatus row={retry()} now={props.now} />}</Show>
                <Show when={!detail().running && detail().last_attempt}>
                  {(attempt) => (
                    <p class="metadata">
                      Dernière tentative · {attempt().agent_kind} · {duration(attempt().seconds_running)}
                    </p>
                  )}
                </Show>
                <CurrentActivity step={detail().current_activity} now={props.now} />
                <Show when={detail().last_result}>
                  {(result) => <ResultStatus prefix="Dernier résultat" result={result()} now={props.now} />}
                </Show>
                <Show when={!detail().running && !detail().retry && !detail().last_result}>
                  <p class="empty-inline">Aucune tentative active ou relance planifiée.</p>
                </Show>
              </section>

              <section class="detail-block" aria-labelledby="detail-summary">
                <h3 id="detail-summary">Dernier compte rendu de tour</h3>
                <Show
                  when={detail().last_turn_summary}
                  fallback={<p class="empty-inline">Aucun compte rendu de fin de tour enregistré.</p>}
                >
                  {(summary) => <pre class="turn-summary">{summary()}</pre>}
                </Show>
              </section>

              <section class="detail-block" aria-labelledby="detail-timeline">
                <h3 id="detail-timeline">
                  Timeline d’activité <span class="section-count">{number.format(timeline().length)} / 50</span>
                </h3>
                <Show when={timeline().length > 0} fallback={<p class="empty-inline">Aucune activité enregistrée.</p>}>
                  <ol class="timeline" id="activity-steps">
                    <For each={expanded() ? timeline() : timeline().slice(0, previewSize)}>
                      {(step) => (
                        <li class="timeline-item" data-kind={step.kind} data-status={step.status ?? ''}>
                          <ActivityHeading step={step} now={props.now} />
                          <p class="step-summary" title={step.summary}>
                            {step.kind === 'command' ? '$ ' : step.kind === 'tool' ? '> ' : ''}
                            {step.summary}
                          </p>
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
            <div class="inspector-body" hidden={!gitOpen()}>
              <section class="detail-block" aria-labelledby="detail-git">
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
                          {' '}
                          (+{number.format(git().commits_ahead_total)}{' '}
                          {git().commits_ahead_total > 1 ? 'commits' : 'commit'})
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
                      <details open>
                        <summary>
                          Commits locaux en avance{' '}
                          <span class="section-count">{number.format(git().commits_ahead_total)}</span>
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
                              {' sur '}
                              {number.format(git().commits_ahead_total)}.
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
                              <li class="git-file">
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
            </div>
          </>
        )}
      </Show>
    </aside>
  );
}
