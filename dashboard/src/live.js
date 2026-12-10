export function connectDashboard({
  update,
  status,
  fetchState = fetch,
  openEvents = (url) => new EventSource(url),
}) {
  const request = new AbortController();
  let events;

  async function connect() {
    try {
      const response = await fetchState('/api/v1/state', { signal: request.signal });
      if (!response.ok) throw new Error('Snapshot unavailable');
      const snapshot = await response.json();
      if (!request.signal.aborted) update(snapshot);
    } catch {
      if (!request.signal.aborted) status('reconnecting');
    }
    if (request.signal.aborted) return;

    events = openEvents('/api/v1/events');
    events.addEventListener('state', (event) => {
      update(JSON.parse(event.data));
      status('live');
    });
    events.onerror = () => status('reconnecting');
  }

  void connect();
  return () => {
    request.abort();
    events?.close();
  };
}

export async function fetchIssueDetail(identifier, { fetchDetail = fetch, signal } = {}) {
  try {
    const response = await fetchDetail(`/api/v1/${encodeURIComponent(identifier)}`, { signal });
    if (response.status === 404) {
      return { ok: false, notFound: true };
    }
    if (!response.ok) {
      return { ok: false, notFound: false };
    }
    const detail = await response.json();
    return { ok: true, detail };
  } catch (error) {
    if (error?.name === 'AbortError') {
      return { ok: false, aborted: true };
    }
    return { ok: false, notFound: false };
  }
}
