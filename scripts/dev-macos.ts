/** Rebuilds and restarts the macOS app when its sources change. */
import { spawn, type ChildProcess } from 'node:child_process';
import { mkdirSync, watch } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const macos = join(root, 'apps/macos');
const env = {
  ...process.env,
  // Keeps the installed app's library out of reach of development builds.
  HURRIYET_DATA_DIR: process.env.HURRIYET_DATA_DIR ?? join(macos, 'target/dev-data'),
  CARGO_PROFILE_DEV_DEBUG: 'line-tables-only',
};

/** Without it, laying out and drawing the text takes longer than a frame. */
const FAST_LIBRARIES = ['opt-level=2', 'debug=false'].flatMap((setting) => [
  '--config',
  `profile.dev.package."*".${setting}`,
]);

let app: ChildProcess | undefined;
let timer: NodeJS.Timeout | undefined;
let building = false;
let appChanged = true;
let coreChanged = true;

function run(command: string, args: string[], cwd: string): Promise<boolean> {
  return new Promise((resolve) => {
    spawn(command, args, { cwd, env, stdio: 'inherit' })
      .on('error', (error) => {
        console.error(error.message);
        resolve(false);
      })
      .on('exit', (code) => resolve(code === 0));
  });
}

async function stopApp() {
  const running = app;
  if (!running || running.exitCode !== null || running.signalCode !== null) return;
  const exited = new Promise((resolve) => running.once('exit', resolve));
  running.kill();
  await exited;
}

async function rebuild() {
  if (building) return;
  building = true;
  while (appChanged || coreChanged) {
    const core = coreChanged;
    appChanged = coreChanged = false;
    if (core && !(await run('npm', ['run', 'build:macos-core'], root))) {
      console.error('[dev:macos] core build failed, waiting for changes');
      continue;
    }
    if (!(await run('cargo', ['build', '--locked', ...FAST_LIBRARIES], macos))) {
      console.error('[dev:macos] cargo build failed, waiting for changes');
      continue;
    }
    if (appChanged || coreChanged) continue;
    await stopApp();
    app = spawn(join(macos, 'target/debug/hurriyet'), { cwd: macos, env, stdio: 'inherit' });
    app.on('error', (error) => console.error(error.message));
    console.log('[dev:macos] app started, watching for changes');
  }
  building = false;
}

function onChange(core: boolean) {
  if (core) coreChanged = true;
  else appChanged = true;
  clearTimeout(timer);
  timer = setTimeout(rebuild, 150);
}

mkdirSync(env.HURRIYET_DATA_DIR, { recursive: true });
watch(join(macos, 'src'), { recursive: true }, () => onChange(false));
watch(join(macos, 'bundle/releases'), () => onChange(false));
watch(join(macos, 'vendor'), { recursive: true }, () => onChange(false));
watch(macos, (_, file) => {
  if (file === 'Cargo.toml' || file === 'Cargo.lock') onChange(false);
});
watch(join(root, 'packages/core/src'), { recursive: true }, () => onChange(true));
watch(join(macos, 'core'), (_, file) => {
  if (file?.endsWith('.ts')) onChange(true);
});
for (const signal of ['SIGINT', 'SIGTERM'] as const) {
  process.on(signal, () => {
    app?.kill();
    process.exit();
  });
}
void rebuild();
