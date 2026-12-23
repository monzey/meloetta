import assert from 'node:assert/strict';
import test from 'node:test';
import { connectCatalog, connectDashboard, fetchIssueDetail, loadWorkflowCatalog, postOperator, retryIssue } from './live.js';

test('fetches details and sends retry requests in the selected workflow', async () => {
  const location = globalThis.location;
  globalThis.location = { pathname: '/workflows/2/' };
  try {
    const detail = await fetchIssueDetail('GH-1', {
      fetchDetail: async (url) => {
        assert.equal(url, '/workflows/2/api/v1/GH-1');
        return { ok: true, json: async () => ({ issue_identifier: 'GH-1' }) };
      },
    });
    assert.equal(detail.ok, true);
    const retry = await retryIssue('GH-1', {
      postRetry: async (url) => {
        assert.equal(url, '/workflows/2/api/v1/GH-1/retry');
        return { ok: true, status: 202, json: async () => ({}) };
      },
    });
    assert.equal(retry.ok, true);
  } finally {
    globalThis.location = location;
  }
});

test('loads initial state and resynchronizes after the stream reconnects', async () => {
  const values = [];
  const statuses = [];
  let receive;
  const events = {
    addEventListener(name, callback) {
      assert.equal(name, 'state');
      receive = (revision) => callback({ data: JSON.stringify({ revision }) });
    },
    close() { this.closed = true; },
  };
  const disconnect = connectDashboard({
    update: ({ revision }) => values.push(revision),
    status: (status) => statuses.push(status),
    fetchState: async (url) => {
      assert.equal(url, '/api/v1/state');
      return { ok: true, json: async () => ({ revision: 1 }) };
    },
    openEvents: (url) => {
      assert.equal(url, '/api/v1/events');
      assert.deepEqual(values, [1]);
      return events;
    },
  });
  await new Promise(setImmediate);

  receive(2);
  events.onerror();
  receive(5);
  disconnect();
  assert.deepEqual(values, [1, 2, 5]);
  assert.deepEqual(statuses, ['live', 'reconnecting', 'live']);
  assert.ok(events.closed);
});

test('recovers through the event stream when the initial snapshot is unavailable', async () => {
  const statuses = [];
  const values = [];
  let receive;
  const disconnect = connectDashboard({
    update: ({ revision }) => values.push(revision),
    status: (status) => statuses.push(status),
    fetchState: async () => ({ ok: false }),
    openEvents: () => ({
      addEventListener(_name, callback) {
        receive = callback;
      },
      close() {},
    }),
  });
  try {
    await new Promise(setImmediate);
    assert.deepEqual(statuses, ['reconnecting']);
    assert.deepEqual(values, []);

    receive({ data: JSON.stringify({ revision: 1 }) });
    assert.deepEqual(statuses, ['reconnecting', 'live']);
    assert.deepEqual(values, [1]);
  } finally {
    disconnect();
  }
});

test('fetches ticket detail, encodes identifier, and distinguishes 404 from errors', async () => {
  const seen = [];
  const ok = await fetchIssueDetail('GH-40', {
    fetchDetail: async (url) => {
      seen.push(url);
      return {
        ok: true,
        status: 200,
        json: async () => ({ issue_identifier: 'GH-40', git: null, activity: [] }),
      };
    },
  });
  assert.deepEqual(seen, ['/api/v1/GH-40']);
  assert.equal(ok.ok, true);
  assert.equal(ok.detail.issue_identifier, 'GH-40');

  const missing = await fetchIssueDetail('GH/404', {
    fetchDetail: async (url) => {
      assert.equal(url, '/api/v1/GH%2F404');
      return { ok: false, status: 404 };
    },
  });
  assert.deepEqual(missing, { ok: false, notFound: true });

  const failed = await fetchIssueDetail('GH-500', {
    fetchDetail: async () => ({ ok: false, status: 500 }),
  });
  assert.deepEqual(failed, { ok: false, notFound: false });
});

test('retries an issue via POST without disrupting the SSE stream and surfaces API errors', async () => {
  const requests = [];
  const accepted = await retryIssue('GH/69', {
    postRetry: async (url, options) => {
      requests.push({ url, options });
      return {
        ok: true,
        status: 202,
        json: async () => ({ queued: true, issue_identifier: 'GH/69', previous_state: 'blocked' }),
      };
    },
  });
  assert.equal(requests.length, 1);
  assert.equal(requests[0].url, '/api/v1/GH%2F69/retry');
  assert.equal(requests[0].options.method, 'POST');
  assert.equal(accepted.ok, true);
  assert.equal(accepted.status, 202);
  assert.equal(accepted.payload.queued, true);

  const conflict = await retryIssue('GH-69', {
    postRetry: async () => ({
      ok: false,
      status: 409,
      json: async () => ({ error: { code: 'issue_already_running', message: 'Issue already has an active attempt' } }),
    }),
  });
  assert.deepEqual(conflict, {
    ok: false,
    status: 409,
    code: 'issue_already_running',
    message: 'Issue already has an active attempt',
  });

  const networkError = await retryIssue('GH-69', {
    postRetry: async () => {
      throw new Error('offline');
    },
  });
  assert.deepEqual(networkError, {
    ok: false,
    status: 0,
    code: 'network_error',
    message: null,
  });
});

test('posts refresh and drain on the same origin and reports transport errors', async () => {
  const seen = [];
  const refresh = await postOperator('refresh', {
    post: async (url, options) => {
      seen.push({ url, options });
      return { ok: true, status: 202, json: async () => ({ queued: true, coalesced: false }) };
    },
  });
  assert.equal(seen[0].url, '/api/v1/refresh');
  assert.equal(seen[0].options.method, 'POST');
  assert.equal(seen[0].options.body, '{}');
  assert.equal(refresh.ok, true);
  assert.equal(refresh.payload.coalesced, false);

  const drain = await postOperator('drain', {
    post: async (url) => {
      assert.equal(url, '/workflows/1/api/v1/drain');
      return {
        ok: false,
        status: 403,
        json: async () => ({ error: { code: 'forbidden_origin', message: 'cross-origin' } }),
      };
    },
    path: '/workflows/1/api/v1/drain',
  });
  assert.deepEqual(drain, {
    ok: false,
    status: 403,
    code: 'forbidden_origin',
    message: 'cross-origin',
  });

  const offline = await postOperator('refresh', {
    post: async () => {
      throw new Error('offline');
    },
  });
  assert.equal(offline.code, 'network_error');
});

test('loads the workflow catalog only on the instance root', async () => {
  const nested = await loadWorkflowCatalog({
    pathname: '/workflows/2/',
    fetchCatalog: async () => {
      throw new Error('should not fetch');
    },
  });
  assert.equal(nested, null);

  const catalog = await loadWorkflowCatalog({
    pathname: '/',
    fetchCatalog: async (url) => {
      assert.equal(url, '/api/v1/workflows');
      return { ok: true, json: async () => ({ workflows: [{ rank: 1 }] }) };
    },
  });
  assert.equal(catalog.workflows[0].rank, 1);

  const mono = await loadWorkflowCatalog({
    pathname: '/',
    fetchCatalog: async () => ({ ok: false, status: 404 }),
  });
  assert.equal(mono, null);
});

test('refreshes the catalog when any workflow stream emits state', async () => {
  const catalogs = [];
  const statuses = [];
  const sources = [];
  let revision = 0;
  const disconnect = connectCatalog({
    update: (catalog) => catalogs.push(catalog.revision),
    status: (status) => statuses.push(status),
    fetchCatalog: async () => {
      revision += 1;
      return { ok: true, json: async () => ({ revision, workflows: [{ prefix: '/workflows/1/' }] }) };
    },
    openEvents: (url) => {
      assert.equal(url, '/workflows/1/api/v1/events');
      const events = {
        addEventListener(name, callback) {
          assert.equal(name, 'state');
          this.receive = callback;
        },
        close() { this.closed = true; },
      };
      sources.push(events);
      return events;
    },
  });
  await new Promise(setImmediate);
  sources[0].receive();
  await new Promise(setImmediate);
  disconnect();
  assert.deepEqual(catalogs, [1, 2]);
  assert.deepEqual(statuses, ['live']);
  assert.ok(sources[0].closed);
});
