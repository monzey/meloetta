export function visibleResults(issues, filter) {
  const rows = (issues ?? []).filter((row) => row.last_result)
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
