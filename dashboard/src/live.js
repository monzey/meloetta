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

export async function postOperator(action, { post = fetch, path = apiPath(action) } = {}) {
  try {
    const response = await post(path, {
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

export function loadWorkflowCatalog({ fetchCatalog = fetch, pathname = globalThis.location?.pathname ?? '/' } = {}) {
  if (/^\/workflows\/\d+\/?$/.test(pathname)) {
    return Promise.resolve(null);
  }
  return fetchCatalog('/api/v1/workflows').then(async (response) => {
    if (!response.ok) return null;
    const catalog = await response.json();
    return Array.isArray(catalog?.workflows) ? catalog : null;
  }).catch(() => null);
}

export function connectCatalog({
  update,
  status,
  fetchCatalog = fetch,
  openEvents = (url) => new EventSource(url),
}) {
  const request = new AbortController();
  const sources = [];
  let closed = false;

  async function pull() {
    const response = await fetchCatalog('/api/v1/workflows', { signal: request.signal });
    if (!response.ok) throw new Error('catalog unavailable');
    const catalog = await response.json();
    if (!closed) update(catalog);
    return catalog;
  }

  async function connect() {
    try {
      const catalog = await pull();
      if (closed) return;
      const workflows = catalog.workflows ?? [];
      if (workflows.length === 0) status('live');
      for (const workflow of workflows) {
        const events = openEvents(`${workflow.prefix}api/v1/events`);
        sources.push(events);
        events.addEventListener('state', () => {
          status('live');
          void pull().catch(() => {
            if (!closed) status('reconnecting');
          });
        });
        events.onerror = () => {
          if (!closed) status('reconnecting');
        };
      }
    } catch {
      if (!closed) status('reconnecting');
    }
  }

  void connect();
  return () => {
    closed = true;
    request.abort();
    for (const source of sources) source.close();
  };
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
