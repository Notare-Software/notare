// Drives apps/test-angular in headless Chromium: the song menu, then Play,
// Pause and Rewind on every song, sideways and downwards. Run
// `pnpm app:angular:prepare` first. It builds the app and serves it, or uses a
// server that is running when given its address:
//   node scripts/test-angular-app.mjs http://localhost:4200
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const root = fileURLToPath(new URL('..', import.meta.url));
const app = join(root, 'apps/test-angular');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.json': 'application/json', '.wasm': 'application/wasm', '.woff2': 'font/woff2' };

let server;
let base = process.argv[2]?.replace(/\/$/, '');
if (!base) {
  execFileSync('pnpm', ['build'], { cwd: app, stdio: 'inherit' });
  const dist = join(app, 'dist/test-angular/browser');
  server = createServer((req, res) => {
    const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname));
    // The app's own addresses, such as /songs/joy-to-the-world, have no extension.
    const file = join(dist, extname(path) ? path : 'index.html');
    if (!existsSync(file)) return void res.writeHead(404).end();
    res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream' }).end(readFileSync(file));
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  base = `http://127.0.0.1:${server.address().port}`;
}

const samples = readdirSync(join(root, 'samples')).filter((f) => f.endsWith('.notare')).map((f) => f.slice(0, -'.notare'.length));
const browser = await chromium.launch();
let failed = false;
async function check(name, viewport, fn) {
  const tab = await browser.newPage({ viewport });
  const problems = [];
  tab.on('pageerror', (error) => problems.push(error.message));
  tab.on('console', (message) => message.type() === 'error' && problems.push(message.text()));
  tab.on('response', (response) => response.status() >= 400 && problems.push(`${response.status()} ${response.url()}`));
  try {
    await fn(tab);
    assert.deepEqual(problems, []);
    console.log(`ok   ${name}`);
  } catch (error) {
    failed = true;
    console.log(`FAIL ${name}\n${error.stack ?? error}\n${problems.join('\n')}`);
  } finally {
    await tab.close();
  }
}

const state = (tab) =>
  tab.evaluate(() => {
    const v = document.querySelector('notare-viewer');
    const { mode, timeline } = v.layout;
    return {
      mode,
      playing: v.playing,
      ms: v.position.ms,
      line: v.position.line,
      firstBar: timeline.bars[0].number,
      totalMs: timeline.totalMs,
      scroll: mode === 'panorama' ? v.scrollLeft : v.scrollTop,
    };
  });

/** Opens a song from the menu, and plays, pauses and rewinds it. */
async function playThrough(tab, id, mode) {
  await tab.goto(base);
  await tab.locator(`a[href$="/songs/${id}"]`).click();
  await tab.waitForFunction(() => document.querySelector('notare-viewer')?.layout);
  const start = await state(tab);
  assert.equal(start.mode, mode);
  assert.ok(await tab.locator('h1').textContent());

  await tab.getByRole('button', { name: 'Play' }).click();
  await tab.waitForTimeout(500);
  assert.ok((await state(tab)).ms > 0, 'the song plays');
  // On to the middle of the song, where the view has had to move.
  await tab.evaluate((ms) => document.querySelector('notare-viewer').jumpTo({ ms }), start.totalMs / 2);
  await tab.waitForTimeout(700);
  const a = await state(tab);
  await tab.waitForTimeout(1000);
  const b = await state(tab);
  assert.ok(b.playing && b.ms > a.ms);
  assert.ok(a.scroll > 0, 'the view followed');
  if (mode === 'panorama') assert.ok(b.scroll > a.scroll, 'the view keeps moving');

  await tab.getByRole('button', { name: 'Pause' }).click();
  const paused = await state(tab);
  await tab.waitForTimeout(300);
  const held = await state(tab);
  assert.equal(held.playing, false);
  assert.equal(held.ms, paused.ms);

  await tab.getByRole('button', { name: 'Rewind' }).click();
  await tab.waitForTimeout(700);
  const rewound = await state(tab);
  assert.equal(rewound.ms, 0);
  assert.ok(rewound.scroll < 2, `scrolled back to the start, not ${rewound.scroll}`);
  assert.equal(rewound.playing, false);
  await tab.getByText(start.firstBar === 0 ? 'Pickup' : 'Bar 1', { exact: true }).waitFor({ timeout: 1000 });
}

const landscape = { width: 844, height: 390 };
const portrait = { width: 390, height: 844 };
try {
  await check('the menu lists every sample', portrait, async (tab) => {
    await tab.goto(base);
    await tab.locator('li a').first().waitFor();
    const hrefs = await tab.locator('li a').evaluateAll((links) => links.map((a) => a.getAttribute('href').split('/').pop()));
    assert.deepEqual(hrefs.sort(), samples.sort());
  });
  for (const id of samples) {
    await Promise.all([
      check(`${id}: play, pause and rewind sideways`, landscape, (tab) => playThrough(tab, id, 'panorama')),
      check(`${id}: play, pause and rewind downwards`, portrait, (tab) => playThrough(tab, id, 'wrapped')),
    ]);
  }
  await check('rewind while playing plays on from the start', landscape, async (tab) => {
    await tab.goto(`${base}/songs/${samples[0]}`);
    await tab.waitForFunction(() => document.querySelector('notare-viewer')?.layout);
    await tab.getByRole('button', { name: 'Play' }).click();
    await tab.waitForTimeout(1500);
    await tab.getByRole('button', { name: 'Rewind' }).click();
    await tab.waitForTimeout(300);
    const s = await state(tab);
    assert.ok(s.playing && s.ms > 0 && s.ms < 1200, `playing ${s.playing} at ${s.ms} ms`);
  });
  await check('the button goes back to Play at the end', landscape, async (tab) => {
    await tab.goto(`${base}/songs/${samples[0]}`);
    await tab.waitForFunction(() => document.querySelector('notare-viewer')?.layout);
    await tab.getByRole('button', { name: 'Play' }).click();
    await tab.evaluate(() => {
      const v = document.querySelector('notare-viewer');
      v.jumpTo({ ms: v.layout.timeline.totalMs - 300 });
    });
    await tab.getByRole('button', { name: 'Play' }).waitFor({ timeout: 3000 });
  });
} finally {
  await browser.close();
  server?.close();
}
process.exit(failed ? 1 : 0);
