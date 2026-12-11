export const number = new Intl.NumberFormat('fr');
export const date = new Intl.DateTimeFormat('fr', { dateStyle: 'medium', timeStyle: 'medium' });

export const connectionLabels = {
  loading: 'Connexion…',
  live: 'En direct',
  reconnecting: 'Connexion interrompue · reconnexion…',
};

export const labels = {
  attempt_launched: 'Tentative lancée',
  attempt_stalled: 'Tentative bloquée',
  turn_started: 'Tour démarré',
  turn_completed: 'Tour terminé',
  agent_activity: 'Activité de l’agent',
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
  pr_merge_conflict: 'Conflit de fusion avec la branche de base',
  review_ready: 'PR prête pour revue',
  retryable_failure: 'Échec avec relance',
  failed: 'Échec définitif',
  cancelled: 'Tentative annulée',
  agent_quota_exhausted: 'Quota épuisé',
  publication_pending: 'Publication en attente',
};

export const reasons = {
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
  grok_executable_unavailable: 'Exécutable Grok indisponible',
  grok_authentication_required: 'Authentification Grok requise',
  grok_permission_denied: 'Action refusée par Grok',
  grok_turn_timeout: 'Délai de la tentative Grok dépassé',
  grok_diagnostic_error: 'Erreur dans les diagnostics Grok',
  grok_missing_result: 'Résultat Grok manquant',
  grok_result_failed: 'Échec signalé par Grok',
  grok_exit_failed: 'Le processus Grok a échoué',
  grok_read_failed: 'Lecture du flux Grok impossible',
  grok_wait_failed: 'Attente du processus Grok impossible',
  grok_invalid_json: 'Sortie JSON Grok invalide',
  grok_invalid_frame: 'Trame Grok invalide',
  grok_prompt_file_unavailable: 'Fichier temporaire de prompt Grok indisponible',
  grok_publication_channel_unavailable: 'Canal de publication Grok indisponible',
  grok_publication_pending: 'Publication Grok en attente',
  workspace_handoff_failed: 'Enregistrement de la remise locale impossible',
  issue_refresh_failed: 'Lecture du ticket impossible',
  review_handoff_pending: 'Remise en revue en attente',
  ci_waiting: 'Prochain contrôle de la CI',
  ci_check_unavailable: 'Contrôle de la CI à réessayer',
  ci_failed: 'Échec de la CI',
  pr_merge_conflict: labels.pr_merge_conflict,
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

export const agents = { codex: 'Codex', antigravity: 'Antigravity', grok: 'Grok' };

export const ciLabels = {
  unknown: 'CI inconnue',
  pending: 'CI en cours',
  success: 'CI réussie',
  failed: 'CI en échec',
};

export const activityKinds = {
  command: 'Commande',
  file: 'Fichier',
  tool: 'Outil',
  message: 'Message',
  thinking: 'Réflexion',
  lifecycle: 'Cycle de vie',
};

export const activityStatuses = {
  running: 'En cours',
  completed: 'Terminé',
  failed: 'Échec',
};

export const gitFileStatuses = {
  added: 'Ajouté',
  modified: 'Modifié',
  deleted: 'Supprimé',
  renamed: 'Renommé',
  copied: 'Copié',
  untracked: 'Non suivi',
  unmerged: 'Conflit',
};

export function seconds(value) {
  return `${number.format(Math.max(0, Math.floor(value)))} s`;
}

export function reason(code) {
  return reasons[code] ?? code.replaceAll('_', ' ');
}
