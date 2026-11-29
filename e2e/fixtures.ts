import { test as base, chromium, type Browser, type Page } from '@playwright/test';
import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { existsSync, lstatSync, mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const executable = resolve('src-tauri/target/debug/bad-boy-budget.exe');
const port = 9333;

export class App {
  page!: Page;
  private browser: Browser | null = null;
  private process: ChildProcess | null = null;
  env: Record<string, string> = {};
  nativeDialogs: string[] = [];

  constructor(readonly dataDir: string) {}

  async launch() {
    this.process = spawn(executable, [], {
      env: {
        ...process.env,
        ...this.env,
        BBB_DATA_DIR: this.dataDir,
        WEBVIEW2_USER_DATA_FOLDER: join(this.dataDir, 'webview'),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
      },
      stdio: 'ignore',
    });
    this.browser = await connect();
    const context = this.browser.contexts()[0];
    this.page = context.pages()[0] ?? (await context.waitForEvent('page'));
    this.page.on('dialog', (dialog) => {
      this.nativeDialogs.push(`${dialog.type()}: ${dialog.message()}`);
      void dialog.dismiss().catch(() => undefined);
    });
    await this.page.waitForURL((url) => url.protocol !== 'about:', { waitUntil: 'load' });
  }

  async close() {
    await this.browser?.close().catch(() => undefined);
    const child = this.process;
    if (child?.pid) {
      const exited = child.exitCode !== null || child.signalCode !== null ? Promise.resolve() : new Promise<void>((r) => child.once('exit', () => r()));
      spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F']);
      await Promise.race([exited, new Promise((r) => setTimeout(r, 10_000))]);
    }
    this.browser = null;
    this.process = null;
    await waitForPortFree();
  }

  async restart() {
    await this.close();
    await this.launch();
  }

  file(...parts: string[]) {
    return join(this.dataDir, ...parts);
  }
}

async function connect(): Promise<Browser> {
  const deadline = Date.now() + 30_000;
  while (Date.now() < deadline) {
    try {
      const response = await fetch(`http://127.0.0.1:${port}/json/version`);
      if (response.ok) return await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
    } catch {
      await new Promise((r) => setTimeout(r, 250));
    }
  }
  throw new Error('The app did not open a CDP endpoint in 30 s');
}

async function waitForPortFree() {
  const deadline = Date.now() + 10_000;
  while (Date.now() < deadline) {
    try {
      await fetch(`http://127.0.0.1:${port}/json/version`);
      await new Promise((r) => setTimeout(r, 250));
    } catch {
      return;
    }
  }
}

async function removeDataDir(dir: string) {
  for (let attempt = 0; attempt < 6; attempt++) {
    try {
      rmSync(dir, { recursive: true, force: true });
      return;
    } catch (error) {
      if (attempt === 5) console.warn(`Could not remove the test data folder ${dir}: ${(error as Error).message}`);
      else await new Promise((r) => setTimeout(r, 250 * 2 ** attempt));
    }
  }
}

function documentsDir() {
  const result = spawnSync('powershell', ['-NoProfile', '-NonInteractive', '-Command', "[Environment]::GetFolderPath('MyDocuments')"], { encoding: 'utf-8' });
  const dir = result.status === 0 ? result.stdout.trim() : '';
  return dir || join(homedir(), 'Documents');
}

export function realDataDirs() {
  return [join(process.env.APPDATA ?? join(homedir(), 'AppData', 'Roaming'), 'com.badboybudget.app'), join(documentsDir(), 'Bad Boy Budget')];
}

export function snapshotDir(dir: string): Record<string, string> {
  const entries: Record<string, string> = {};
  if (!existsSync(dir)) return entries;
  entries['.'] = `dir ${lstatSync(dir).mtimeMs}`;
  const walk = (relative: string) => {
    let names: string[];
    try {
      names = readdirSync(join(dir, relative));
    } catch (error) {
      entries[relative || '.'] += ` unreadable ${(error as NodeJS.ErrnoException).code}`;
      return;
    }
    for (const name of names) {
      const path = relative ? join(relative, name) : name;
      try {
        const stat = lstatSync(join(dir, path));
        entries[path] = stat.isDirectory() ? `dir ${stat.mtimeMs}` : `${stat.size} ${stat.mtimeMs}`;
        if (stat.isDirectory()) walk(path);
      } catch (error) {
        entries[path] = `unreadable ${(error as NodeJS.ErrnoException).code}`;
      }
    }
  };
  walk('');
  return entries;
}

export function snapshotDiff(before: Record<string, string>, after: Record<string, string>) {
  const changes: string[] = [];
  for (const path of new Set([...Object.keys(before), ...Object.keys(after)])) {
    if (!(path in after)) changes.push(`removed ${path}`);
    else if (!(path in before)) changes.push(`added ${path}`);
    else if (before[path] !== after[path]) changes.push(`changed ${path} (${before[path]} -> ${after[path]})`);
  }
  return changes;
}

export const test = base.extend<{ app: App; page: Page }, { realDataGuard: void }>({
  realDataGuard: [
    async ({}, use) => {
      const dirs = realDataDirs();
      const before = dirs.map((dir) => ({ dir, exists: existsSync(dir), entries: snapshotDir(dir) }));
      await use();
      const problems = before.flatMap(({ dir, exists, entries }) => {
        const nowExists = existsSync(dir);
        if (exists !== nowExists) return [`${dir}: ${exists ? 'removed' : 'created'} during the E2E run`];
        return snapshotDiff(entries, snapshotDir(dir)).map((change) => `${dir}: ${change}`);
      });
      if (problems.length) throw new Error(`E2E touched the real data folders:\n${problems.join('\n')}`);
    },
    { scope: 'worker', auto: true },
  ],
  app: async ({}, use, testInfo) => {
    if (!existsSync(executable)) throw new Error('Build the app first: npm run build:e2e');
    const app = new App(mkdtempSync(join(tmpdir(), 'bbb-e2e-')));
    await app.launch();
    await use(app);
    const nativeDialogs = app.nativeDialogs;
    await app.close().catch((error) => console.warn(`Could not close the app: ${(error as Error).message}`));
    if (testInfo.status === testInfo.expectedStatus && !nativeDialogs.length) await removeDataDir(app.dataDir);
    else testInfo.annotations.push({ type: 'data dir', description: app.dataDir });
    if (nativeDialogs.length) throw new Error(`The app opened a native browser dialog instead of the in-app one (TST-026): ${nativeDialogs.join(' | ')}`);
  },
  page: async ({ app }, use) => {
    await use(app.page);
  },
});

export { expect } from '@playwright/test';
