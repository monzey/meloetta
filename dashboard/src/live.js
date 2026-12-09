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
