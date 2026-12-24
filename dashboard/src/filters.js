import { agents, reason } from './labels.js';

export function visibleResults(issues, filter) {
  const rows = (issues ?? [])
    .filter((row) => row.last_result)
    .sort((a, b) => Date.parse(b.last_result.at) - Date.parse(a.last_result.at));
  if (filter === 'ready') {
    return rows.filter((row) => row.last_result?.event === 'review_ready');
  }
  if (filter === 'failed') {
    return rows.filter((row) => {
      const event = row.last_result?.event;
      return event === 'failed' || event === 'retryable_failure';
    });
  }
  return rows;
}

export function definitiveFailures(issues) {
  return (issues ?? []).filter((row) => row.last_result?.event === 'failed').length;
}

export const groups = [
  ['running', 'Actives', 'En cours d’exécution', 'info'],
  ['retrying', 'Relances', 'Relances planifiées', 'warning'],
  ['failed', 'Échecs', 'Échecs — action requise', 'danger'],
  ['ready', 'PR prêtes', 'PR prêtes pour revue', 'good'],
  ['other', '', 'Autres tickets'],
];

export function issueQueue(snapshot) {
  const history = new Map((snapshot.issues ?? []).map((row) => [row.issue_identifier, row]));
  const rows = new Map();
  function add(row, bucket) {
    const id = row.issue_identifier;
    if (!rows.has(id)) rows.set(id, { ...history.get(id), ...row, bucket });
  }
  for (const row of snapshot.running ?? []) add(row, 'running');
  for (const row of snapshot.retrying ?? []) add(row, 'retrying');
  for (const row of visibleResults(snapshot.issues)) {
    const event = row.last_result.event;
    add(row, event === 'review_ready' ? 'ready' : ['failed', 'retryable_failure'].includes(event) ? 'failed' : 'other');
  }
  for (const row of history.values()) add(row, 'other');
  const order = groups.map(([id]) => id);
  return [...rows.values()].sort((a, b) => order.indexOf(a.bucket) - order.indexOf(b.bucket));
}

export function matchesIssue(row, query) {
  if (!query.trim()) return true;
  const agent = row.agent_kind ?? row.last_attempt?.agent_kind;
  const reasons = [row.reason, row.resume_reason, row.last_result?.reason, row.last_event?.reason].filter(Boolean);
  return [row.issue_identifier, row.issue_title, agent, agents[agent], ...reasons, ...reasons.map(reason)]
    .join(' ')
    .toLowerCase()
    .includes(query.trim().toLowerCase());
}
