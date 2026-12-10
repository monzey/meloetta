import assert from 'node:assert/strict';
import test from 'node:test';
import { connectDashboard, fetchIssueDetail } from './live.js';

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
