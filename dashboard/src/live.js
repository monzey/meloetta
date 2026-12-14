const apiPath = (path) => `${globalThis.location?.pathname ?? '/'}api/v1/${path}`;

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
      const response = await fetchState(apiPath('state'), { signal: request.signal });
      if (!response.ok) throw new Error('Snapshot unavailable');
      const snapshot = await response.json();
      if (!request.signal.aborted) update(snapshot);
    } catch {
      if (!request.signal.aborted) status('reconnecting');
    }
    if (request.signal.aborted) return;

    events = openEvents(apiPath('events'));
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
    const response = await fetchDetail(apiPath(encodeURIComponent(identifier)), { signal });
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

export async function retryIssue(identifier, { postRetry = fetch } = {}) {
  try {
    const response = await postRetry(apiPath(`${encodeURIComponent(identifier)}/retry`), {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: '{}',
    });
    let payload = null;
    try {
      payload = await response.json();
    } catch {
      payload = null;
    }
    if (response.ok) {
      return { ok: true, status: response.status, payload };
    }
    return {
      ok: false,
      status: response.status,
      code: payload?.error?.code ?? null,
      message: payload?.error?.message ?? null,
    };
  } catch {
    return { ok: false, status: 0, code: 'network_error', message: null };
  }
}
