import { createHash } from 'node:crypto';
import { spawn } from 'node:child_process';
import { mkdtemp, writeFile, chmod, realpath, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, test } from '@playwright/test';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

test('the served dashboard hydrates, follows SSE, and requests a retry', async ({ page }) => {
  const parent = await mkdtemp(path.join(tmpdir(), 'meloetta-e2e-'));
  const root = await realpath(parent);
  await chmod(root, 0o700);
  const source = await realpath(repo);
  const workflowPath = path.join(root, 'workflow.md');
  await writeFile(
    workflowPath,
    `---
tracker:
  kind: github
  provider:
    repository: example/meloetta
    token: $MELOETTA_E2E_TOKEN
  required_labels: [meloetta]
polling:
  interval_ms: 600000
workspace:
  root: ${root}
  source: ${source}
agent:
  kind: codex
  max_concurrent_agents: 1
codex:
  command: "true"
---
`,
  );
  const canonicalWorkflow = await realpath(workflowPath);
  const hash = createHash('sha256').update(canonicalWorkflow).digest('hex');
  await writeFile(
    path.join(root, `.meloetta-recovery-${hash}.json`),
    JSON.stringify({
      version: 1,
      retries: [
        {
          scope: 'example/meloetta',
          ticket: {
            id: '122',
            identifier: 'GH-122',
            native_ref: { number: 122 },
          },
          workspace: path.join(root, 'GH-122'),
          attempt: 1,
          consecutive_failures: 0,
          due_at: '2099-01-01T00:00:00Z',
          reason: 'e2e',
          resume: null,
          next_agent: null,
          review: null,
          cycle: null,
          review_recovery: null,
          publication: null,
        },
      ],
      quotas: [],
    }),
  );

  const binary = process.env.MELOETTA_BIN ?? path.join(repo, 'target/debug/meloetta');
  const child = spawn(binary, ['--port', '0', '--workflow', canonicalWorkflow], {
    env: { ...process.env, MELOETTA_E2E_TOKEN: 'e2e-token' },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let stderr = '';
  const url = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      reject(new Error(`dashboard did not listen\n${stderr}`));
    }, 30_000);
    const fail = (error) => {
      clearTimeout(timer);
      reject(error);
    };
    child.once('error', (error) => fail(error));
    child.stderr.on('data', (chunk) => {
      stderr += chunk.toString();
      const match = stderr.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match) {
        clearTimeout(timer);
        resolve(match[0]);
      }
    });
    child.once('exit', (code) => {
      fail(new Error(`meloetta exited ${code}\n${stderr}`));
    });
  });

  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    const actions = [];
    page.on('request', request => {
      if (request.method() === 'POST') actions.push(new URL(request.url()).pathname);
    });
    await page.goto(url);
    await expect(page.getByRole('heading', { name: 'MELOETTA // OPS' })).toBeVisible();
    await expect(page.locator('[data-connection]')).toContainText('SSE LIVE');
    const inspector = page.locator('.issue-inspector');
    const row = page.locator('.issue-row').first();
    await expect(inspector).toContainText('GH-122');
    const retries = page.locator('.kpi-card[data-tone="warning"]');
    await retries.click();
    await expect(page.locator('.filter-tab[aria-pressed="true"]')).toContainText('Relances');
    await retries.click();
    await expect(page.locator('.filter-tab[aria-pressed="true"]')).toContainText('Toutes');
    await page.getByRole('button', { name: /^Git / }).click();
    await expect(inspector.getByText('Aperçu Git (copie isolée)')).toBeVisible();
    await page.keyboard.press('/');
    await page.keyboard.type('absent');
    await expect(row).toBeHidden();
    await page.getByRole('searchbox').fill('');
    await page.getByRole('button', { name: /Système/ }).click();
    await expect(page.locator('.telemetry-drawer')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.locator('.telemetry-drawer')).toBeHidden();
    await page.getByRole('button', { name: 'Drainer' }).click();
    await expect(page.getByText('Confirmer le drain ?')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Drainer' })).toBeVisible();
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(inspector).toBeHidden();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
    await row.click();
    await expect(inspector).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(inspector).toBeHidden();
    await page.keyboard.press('ArrowDown');
    await expect(inspector).toHaveCSS('width', '390px');
    await page.getByRole('button', { name: 'Relancer' }).click();
    await page.keyboard.press('Escape');
    await expect(inspector).toBeVisible();
    await page.getByRole('button', { name: 'Relancer' }).click();
    expect(actions).toEqual([]);
    await page.getByText('Confirmer la relance ?').click();
    await expect(page.getByText('Relance demandée. Vérification au prochain cycle.')).toBeVisible();
    expect(actions).toEqual(['/api/v1/GH-122/retry']);
  } finally {
    child.kill('SIGTERM');
    await rm(root, { recursive: true, force: true });
  }
});
