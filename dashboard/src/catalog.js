export function catalogTotals(catalog) {
  const workflows = catalog?.workflows ?? [];
  return {
    loaded: workflows.length,
    active: workflows.filter((item) => (item.counts?.running ?? 0) > 0 || (item.counts?.retrying ?? 0) > 0).length,
    running: workflows.reduce((sum, item) => sum + (item.counts?.running ?? 0), 0),
    retrying: workflows.reduce((sum, item) => sum + (item.counts?.retrying ?? 0), 0),
    ready: workflows.reduce((sum, item) => sum + (item.counts?.ready ?? 0), 0),
    failed: workflows.reduce((sum, item) => sum + (item.counts?.failed ?? 0), 0),
    tokens: workflows.reduce((sum, item) => sum + (item.tokens?.total_tokens ?? 0), 0),
    seconds: workflows.reduce((sum, item) => sum + (item.tokens?.seconds_running ?? 0), 0),
  };
}

export function trackerContext(scope) {
  const project = /^github_project:[^/]+\/(\d+)\/(.+)$/.exec(scope);
  return project
    ? { repository: project[2], tracker: `github_project #${project[1]}` }
    : { repository: scope, tracker: 'github' };
}
