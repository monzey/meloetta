import assert from 'node:assert/strict';
import test from 'node:test';
import { definitiveFailures, issueQueue, matchesIssue, visibleResults } from './filters.js';

const issues = [
  { issue_id: '1', last_result: { event: 'review_ready' } },
  { issue_id: '2', last_result: { event: 'failed' } },
  { issue_id: '3', last_result: { event: 'retryable_failure' } },
  { issue_id: '4', last_result: { event: 'completed' } },
];

test('filters results on the client without dropping retained rows', () => {
  assert.deepEqual(
    visibleResults(issues, 'all').map((row) => row.issue_id),
    ['1', '2', '3', '4']
  );
  assert.deepEqual(
    visibleResults(issues, 'ready').map((row) => row.issue_id),
    ['1']
  );
  assert.deepEqual(
    visibleResults(issues, 'failed').map((row) => row.issue_id),
    ['2', '3']
  );
  assert.equal(definitiveFailures(issues), 1);
  assert.deepEqual(visibleResults(undefined, 'failed'), []);
});

test('orders completed outcomes and excludes tickets without results', () => {
  const rows = [{ last_result: { at: '2026-01-01' } }, {}, { last_result: { at: '2026-02-01' } }];
  assert.deepEqual(visibleResults(rows, 'all'), [rows[2], rows[0]]);
});

test('current state wins over history, with searchable retained metadata', () => {
  const running = { issue_identifier: 'GH-1', agent_kind: 'codex' };
  const retry = { issue_identifier: 'GH-2', reason: 'ci_failed' };
  const rows = issueQueue({
    running: [running],
    retrying: [retry, running],
    issues: [running, retry, { issue_identifier: 'GH-3' }, { issue_identifier: 'GH-4' }].map((row, i) => ({
      ...row,
      issue_title: 'Résumé',
      last_result: { event: i === 2 ? 'review_ready' : 'failed' },
    })),
  });
  assert.deepEqual(
    rows.map((row) => row.bucket),
    ['running', 'retrying', 'failed', 'ready']
  );
  for (const query of [' GH-1 ', 'résumé', 'Codex']) assert.ok(matchesIssue(rows[0], query));
  assert.ok(matchesIssue(rows[1], 'ci_failed'));
  assert.ok(!matchesIssue(rows[0], 'GH-2'));
  assert.deepEqual(issueQueue({}), []);
});

test('retains a tracked issue even before its first result', () => {
  const row = { issue_identifier: 'GH-5', last_result: null };
  assert.deepEqual(issueQueue({ issues: [row] }), [{ ...row, bucket: 'other' }]);
});
