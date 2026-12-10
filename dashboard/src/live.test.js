import assert from 'node:assert/strict';
import test from 'node:test';
import { connectDashboard } from './live.js';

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
