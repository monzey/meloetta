import assert from 'node:assert/strict';
import test from 'node:test';
import { definitiveFailures, visibleResults } from './filters.js';

const issues = [
  { issue_id: '1', last_result: { event: 'review_ready' } },
  { issue_id: '2', last_result: { event: 'failed' } },
  { issue_id: '3', last_result: { event: 'retryable_failure' } },
  { issue_id: '4', last_result: { event: 'completed' } },
];

test('filters results on the client without dropping retained rows', () => {
  assert.deepEqual(visibleResults(issues, 'all').map((row) => row.issue_id), ['1', '2', '3', '4']);
  assert.deepEqual(visibleResults(issues, 'ready').map((row) => row.issue_id), ['1']);
  assert.deepEqual(visibleResults(issues, 'failed').map((row) => row.issue_id), ['2', '3']);
  assert.equal(definitiveFailures(issues), 1);
  assert.deepEqual(visibleResults(undefined, 'failed'), []);
});

test('orders completed outcomes and excludes tickets without results', () => {
  const rows = [{ last_result: { at: '2026-01-01' } }, {}, { last_result: { at: '2026-02-01' } }];
  assert.deepEqual(visibleResults(rows, 'all'), [rows[2], rows[0]]);
});
