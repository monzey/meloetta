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
    await page.goto(url);
    await expect(page.getByRole('heading', { name: 'MELOETTA // OPS' })).toBeVisible();
    await expect(page.locator('[data-connection]')).toContainText('SSE LIVE');
    await expect(page.locator('.ops-side')).toHaveCSS('width', '350px');
    await expect(page.locator('.retry-id .ticket-id')).toHaveCSS('color', 'rgb(251, 146, 60)');
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(page.locator('[aria-labelledby="retrying"]')).toHaveCSS('border-top-color', 'rgb(250, 204, 21)');
    await expect(page.locator('.usage-global .metrics > div').nth(1)).toBeHidden();
    await expect(page.locator('.usage-global .metrics > div').last()).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.getByRole('button', { name: 'Détails' }).first().click();
    await expect(page.getByRole('heading', { level: 2, name: 'GH-122' })).toBeVisible();
    await expect(page.locator('dialog')).toHaveCSS('width', '720px');
    await page.getByRole('button', { name: 'Relancer' }).click();
    await expect(page.getByText('Relance demandée. Vérification au prochain cycle.')).toBeVisible();
  } finally {
    child.kill('SIGTERM');
    await rm(root, { recursive: true, force: true });
  }
});
