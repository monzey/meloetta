import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

export function exceptionIndex(exceptions) {
  if (!Array.isArray(exceptions)) {
    throw new Error('audit exceptions must be an array');
  }
  const allowed = new Map();
  for (const entry of exceptions) {
    const id = typeof entry?.id === 'string' ? entry.id.trim() : '';
    const reason = typeof entry?.reason === 'string' ? entry.reason.trim() : '';
    if (!id || !reason) {
      throw new Error('each audit exception needs a non-empty id and reason');
    }
    allowed.set(id, reason);
  }
  return allowed;
}

function vulnerabilityIds(name, vulnerability) {
  const ids = new Set([name]);
  for (const item of vulnerability?.via ?? []) {
    if (typeof item === 'string') {
      ids.add(item);
      continue;
    }
    if (!item || typeof item !== 'object') continue;
    if (typeof item.url === 'string') {
      const advisory = item.url.match(/GHSA-[0-9a-z-]+/i);
      if (advisory) ids.add(advisory[0]);
    }
    if (item.source != null) ids.add(String(item.source));
    if (typeof item.name === 'string') ids.add(item.name);
  }
  return ids;
}

export function unjustifiedVulnerabilities(report, exceptions) {
  const allowed = exceptionIndex(exceptions);
  const vulnerabilities = report?.vulnerabilities ?? {};
  const justified = new Set();
  let changed = true;
  while (changed) {
    changed = false;
    for (const [name, vulnerability] of Object.entries(vulnerabilities)) {
      if (justified.has(name)) continue;
      const ids = vulnerabilityIds(name, vulnerability);
      if ([...ids].some((id) => allowed.has(id) || justified.has(id))) {
        justified.add(name);
        changed = true;
      }
    }
  }
  return Object.entries(vulnerabilities)
    .filter(([name]) => !justified.has(name))
    .map(([name, vulnerability]) => ({
      name,
      severity: vulnerability.severity ?? 'unknown',
      ids: [...vulnerabilityIds(name, vulnerability)],
    }));
}

function readExceptions() {
  return JSON.parse(readFileSync(path.join(root, 'audit-exceptions.json'), 'utf8'));
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  let exceptions;
  try {
    exceptions = readExceptions();
    exceptionIndex(exceptions);
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
  const audit = spawnSync('npm', ['audit', '--json'], { cwd: root, encoding: 'utf8' });
  if (audit.error) {
    console.error(audit.error.message);
    process.exit(1);
  }
  let report;
  try {
    report = JSON.parse(audit.stdout || '{}');
  } catch {
    console.error(audit.stderr || audit.stdout || 'npm audit returned invalid JSON');
    process.exit(1);
  }
  if (report.error) {
    console.error(report.error.summary || JSON.stringify(report.error));
    process.exit(1);
  }
  const unjustified = unjustifiedVulnerabilities(report, exceptions);
  if (unjustified.length > 0) {
    console.error('Unjustified npm vulnerabilities:');
    for (const item of unjustified) {
      console.error(`- ${item.name} (${item.severity})`);
    }
    process.exit(1);
  }
  if (audit.status !== 0 && Object.keys(report.vulnerabilities ?? {}).length === 0) {
    console.error(audit.stderr || 'npm audit failed');
    process.exit(audit.status || 1);
  }
}
