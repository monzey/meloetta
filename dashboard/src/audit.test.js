import assert from 'node:assert/strict';
import test from 'node:test';
import { exceptionIndex, unjustifiedVulnerabilities } from '../scripts/audit.mjs';

test('rejects an audit exception without a reason', () => {
  assert.throws(() => exceptionIndex([{ id: 'GHSA-0000-0000-0000', reason: '   ' }]), /reason/);
  assert.throws(() => exceptionIndex([{ id: '', reason: 'motif' }]), /id/);
});

test('fails closed unless a vulnerability id is justified', () => {
  const report = {
    vulnerabilities: {
      leftpad: {
        severity: 'high',
        via: [{ source: 123, name: 'leftpad', url: 'https://github.com/advisories/GHSA-abcd-efgh-ijkl' }],
      },
    },
  };
  assert.equal(unjustifiedVulnerabilities(report, []).length, 1);
  assert.deepEqual(
    unjustifiedVulnerabilities(report, [{ id: 'GHSA-abcd-efgh-ijkl', reason: 'faux positif documenté' }]),
    [],
  );
  assert.equal(
    unjustifiedVulnerabilities(report, [{ id: 'autre', reason: 'ne couvre pas leftpad' }]).length,
    1,
  );
});

test('a justified advisory also covers packages that only depend on it', () => {
  const report = {
    vulnerabilities: {
      parse5: {
        severity: 'high',
        via: [{ source: 1, name: 'parse5', url: 'https://github.com/advisories/GHSA-wp8c-jm64-5g84' }],
      },
      plugin: { severity: 'high', via: ['parse5'] },
      preset: { severity: 'high', via: ['plugin'] },
    },
  };
  assert.equal(unjustifiedVulnerabilities(report, []).length, 3);
  assert.deepEqual(
    unjustifiedVulnerabilities(report, [{ id: 'GHSA-wp8c-jm64-5g84', reason: 'compilation locale uniquement' }]),
    [],
  );
});
