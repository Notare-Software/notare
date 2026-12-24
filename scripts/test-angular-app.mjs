// Drives apps/test-angular in headless Chromium: the song menu, then Play,
// Pause and Rewind on every song, sideways and downwards. Run
// `pnpm app:angular:prepare` first. It builds the app and serves it, or uses a
// server that is running when given its address:
//   node scripts/test-angular-app.mjs http://localhost:4200
import assert from 'node:assert/strict';
import { execSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
import { sampleIds } from './samples.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const app = join(root, 'apps/test-angular');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.json': 'application/json', '.wasm': 'application/wasm', '.woff2': 'font/woff2' };

let server;
let base = process.argv[2]?.replace(/\/$/, '');
if (!base) {
  execSync('pnpm build', { cwd: app, stdio: 'inherit' });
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

const samples = sampleIds();
// With scroll bars, which headless Chromium leaves out.
const browser = await chromium.launch({ ignoreDefaultArgs: ['--hide-scrollbars'] });
let failed = false;
async function check(name, viewport, fn, { countOff = false } = {}) {
  const tab = await browser.newPage({ viewport });
  // Counting a bar before each song would only make the other checks slower.
  if (!countOff) await tab.addInitScript(() => localStorage.setItem('notare-test-count-off', 'off'));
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
  await tab.locator(`a[href$="/songs/${encodeURI(id)}"]`).click();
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
    const hrefs = await tab.locator('li a').evaluateAll((links) => links.map((a) => decodeURIComponent(a.getAttribute('href').split('/songs/')[1])));
    assert.deepEqual(hrefs.sort(), samples.sort());
  });
  await check('songs in sub folders are under the name of their folder', portrait, async (tab) => {
    const song = (id, title) => ({ id, title, composer: '' });
    const songs = [song('top', 'Top'), song('personal/My song #1', 'Mine'), song('personal/choir/anthem', 'Anthem')];
    const paths = [];
    await tab.route('**/songs/songs.json', (route) => route.fulfill({ json: songs }));
    await tab.route('**/songs/**/*.notare', (route) => {
      paths.push(decodeURIComponent(new URL(route.request().url()).pathname));
      return route.fulfill({ path: join(root, 'fixtures/morning-song.notare.json') });
    });
    await tab.goto(base);
    await tab.locator('li a').first().waitFor();
    assert.deepEqual(await tab.locator('h2, li .title').allTextContents(), ['Top', 'personal', 'Mine', 'personal/choir', 'Anthem']);
    for (const { id, title } of songs.slice(1)) {
      await tab.goto(base);
      await tab.getByRole('link', { name: title }).click();
      for (const again of [false, true]) {
        if (again) await tab.reload();
        await tab.waitForFunction(() => document.querySelector('notare-viewer')?.layout);
        assert.equal(await tab.locator('h1').textContent(), title);
        assert.equal(paths.pop(), `/songs/${id}.notare`);
      }
    }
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
  // The reader takes over from auto-scroll in each way there is.
  const open = async (tab) => {
    await tab.goto(`${base}/songs/${samples[0]}`);
    await tab.waitForFunction(() => document.querySelector('notare-viewer')?.layout);
    await tab.getByRole('button', { name: 'Play' }).click();
  };
  /** The beat at the focal point, as a share of the view. */
  const beatAt = (tab) =>
    tab.evaluate(() => {
      const v = document.querySelector('notare-viewer');
      return (v.position.x * v.staffSpace - v.scrollLeft) / v.clientWidth;
    });
  const resumes = async (tab) => {
    await tab.waitForTimeout(400);
    const a = await state(tab);
    await tab.waitForTimeout(600);
    const b = await state(tab);
    assert.ok(a.playing && b.ms > a.ms && b.ms < a.ms + 1500, `from ${a.ms} to ${b.ms} ms`);
    assert.ok(b.scroll > a.scroll && b.scroll < a.scroll + 100, `from ${a.scroll} to ${b.scroll} px`);
  };
  await check('mouse wheel: playing goes on from there, and from the very start', landscape, async (tab) => {
    await open(tab);
    await tab.mouse.move(400, 200);
    for (let i = 0; i < 10; i++) await tab.mouse.wheel(0, 120);
    await tab.waitForTimeout(100);
    const s = await state(tab);
    assert.ok(Math.abs(s.scroll - 1200) < 2, `scrolled to ${s.scroll}`);
    assert.ok(Math.abs((await beatAt(tab)) - 0.5) < 0.02, `beat at ${await beatAt(tab)}`);
    // Nothing moves until the reader has stopped.
    for (let i = 0; i < 5; i++) {
      await tab.mouse.wheel(0, i % 2 ? 2 : -2);
      await tab.waitForTimeout(100);
    }
    assert.ok(Math.abs((await state(tab)).scroll - s.scroll) <= 2);
    await resumes(tab);
    for (let i = 0; i < 12; i++) await tab.mouse.wheel(0, -120);
    await tab.waitForTimeout(100);
    const back = await state(tab);
    assert.equal(back.scroll, 0);
    assert.ok(back.ms < 200, `at ${back.ms} ms`);
  });
  await check('scrolling while paused moves the place that Play starts from', landscape, async (tab) => {
    await open(tab);
    await tab.getByRole('button', { name: 'Pause' }).click();
    await tab.mouse.move(400, 200);
    for (let i = 0; i < 10; i++) await tab.mouse.wheel(0, 120);
    await tab.waitForTimeout(400);
    const a = await state(tab);
    assert.equal(a.playing, false);
    assert.ok(Math.abs(a.scroll - 1200) < 2 && a.ms > 5000);
    await tab.getByRole('button', { name: 'Play' }).click();
    await resumes(tab);
    assert.ok((await state(tab)).ms < a.ms + 2500);
  });
  await check('keys: playing goes on from there', landscape, async (tab) => {
    await open(tab);
    await tab.locator('notare-viewer').evaluate((v) => { v.tabIndex = 0; v.focus(); });
    for (let i = 0; i < 15; i++) { await tab.keyboard.press('ArrowRight'); await tab.waitForTimeout(80); }
    const end = await state(tab);
    for (let i = 0; i < 6; i++) { await tab.keyboard.press('ArrowLeft'); await tab.waitForTimeout(120); }
    const back = await state(tab);
    assert.ok(end.scroll > 0 && back.scroll < end.scroll, `${end.scroll} then ${back.scroll}`);
    await resumes(tab);
  });
  await check('scroll bar: a held drag holds the song', landscape, async (tab) => {
    await open(tab);
    const box = await tab.locator('notare-viewer').boundingBox();
    const bar = await tab.locator('notare-viewer').evaluate((v) => v.offsetHeight - v.clientHeight);
    assert.ok(bar > 0, 'there is a scroll bar');
    const y = box.y + box.height - bar / 2;
    await tab.mouse.move(30, y);
    await tab.mouse.down();
    await tab.mouse.move(230, y, { steps: 5 });
    await tab.waitForTimeout(200);
    const a = await state(tab);
    assert.ok(a.scroll > 100, `scrolled to ${a.scroll}`);
    await tab.waitForTimeout(600);
    const b = await state(tab);
    assert.equal(b.scroll, a.scroll);
    assert.equal(b.ms, a.ms);
    await tab.mouse.up();
    await tab.mouse.move(400, 200);
    await resumes(tab);
  });
  for (const [mode, viewport, dx, dy] of [['sideways', landscape, -300, 0], ['downwards', portrait, 0, -300]]) {
    await check(`touch, ${mode}: a finger holds the song and moves it`, viewport, async (tab) => {
      await open(tab);
      const cdp = await tab.context().newCDPSession(tab);
      await cdp.send('Emulation.setTouchEmulationEnabled', { enabled: true });
      const touch = (type, x, y) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y }] });
      const [x, y] = [viewport.width * 0.8, viewport.height * 0.6];
      await touch('touchStart', x, y);
      for (let i = 1; i <= 10; i++) await touch('touchMove', x + (dx * i) / 10, y + (dy * i) / 10);
      await tab.waitForTimeout(200);
      const a = await state(tab);
      assert.ok(a.scroll > 200, `scrolled to ${a.scroll}`);
      await tab.waitForTimeout(600);
      const b = await state(tab);
      assert.equal(b.scroll, a.scroll);
      assert.equal(b.ms, a.ms);
      await touch('touchEnd');
      await resumes(tab);
    });
  }
  await check('the theme can be picked, and is remembered', landscape, async (tab) => {
    await tab.emulateMedia({ colorScheme: 'light' });
    const colors = () =>
      tab.evaluate(() => {
        const background = (element) => element && getComputedStyle(element).backgroundColor;
        return [background(document.body), background(document.querySelector('notare-viewer'))];
      });
    const [lightApp, darkApp, lightPage, darkPage] = ['rgb(246, 245, 242)', 'rgb(26, 26, 32)', 'rgb(255, 255, 255)', 'rgb(30, 30, 36)'];
    await open(tab);
    await tab.waitForTimeout(500);
    assert.deepEqual(await colors(), [lightApp, lightPage]);
    const before = await state(tab);
    await tab.getByLabel('Theme').selectOption('Dark');
    await tab.waitForTimeout(300);
    assert.deepEqual(await colors(), [darkApp, darkPage]);
    const after = await state(tab);
    assert.ok(after.playing && after.ms > before.ms, 'the song plays on');
    await tab.reload();
    await tab.waitForFunction(() => document.querySelector('notare-viewer')?.layout);
    await tab.waitForTimeout(300);
    assert.deepEqual(await colors(), [darkApp, darkPage]);
    assert.equal(await tab.getByLabel('Theme').inputValue(), 'dark');
    await tab.emulateMedia({ colorScheme: 'dark' });
    await tab.getByLabel('Theme').selectOption('Light');
    await tab.waitForTimeout(300);
    assert.deepEqual(await colors(), [lightApp, lightPage]);
    await tab.getByLabel('Theme').selectOption('System');
    await tab.waitForTimeout(300);
    assert.deepEqual(await colors(), [darkApp, darkPage]);
  });
  const cursor = (tab) =>
    tab.evaluate(() => getComputedStyle(document.querySelector('notare-viewer').shadowRoot.querySelector('.cursor')).display);
  await check('the cursor is hidden until its button is pressed', landscape, async (tab) => {
    await open(tab);
    await tab.waitForTimeout(300);
    const button = tab.getByRole('button', { name: 'Cursor' });
    assert.equal(await cursor(tab), 'none');
    assert.equal(await button.getAttribute('aria-pressed'), 'false');
    await button.click();
    await tab.waitForTimeout(100);
    assert.equal(await cursor(tab), 'block');
    await tab.reload();
    await tab.getByRole('button', { name: 'Play' }).click();
    await tab.waitForTimeout(500);
    assert.equal(await cursor(tab), 'block', 'remembered');
    await button.click();
    await tab.waitForTimeout(100);
    assert.equal(await cursor(tab), 'none');
  });

  /** The numbers shown from Play until the song moves, and how long that took. */
  const countIn = async (tab, id) => {
    await tab.goto(`${base}/songs/${id}`);
    await tab.waitForFunction(() => document.querySelector('notare-viewer')?.layout);
    await tab.waitForTimeout(300);
    return tab.evaluate(async () => {
      const v = document.querySelector('notare-viewer');
      const begin = performance.now();
      [...document.querySelectorAll('button')].find((b) => b.textContent.includes('Play')).click();
      const numbers = [];
      while (!v.playing && performance.now() - begin < 10_000) {
        await new Promise(requestAnimationFrame);
        const shown = document.querySelector('.count')?.textContent;
        if (shown && shown !== numbers.at(-1)) numbers.push(shown);
      }
      const took = performance.now() - begin;
      await new Promise(requestAnimationFrame);
      return { numbers: numbers.join(' '), took, left: document.querySelector('.count') !== null };
    });
  };
  await Promise.all(
    [
      ['hark-the-herald-angels-sing', '1 2 3 4', (4 * 60_000) / 108],
      ['joy-to-the-world', '1 2', (2 * 60_000) / 92],
      ['away-in-a-manger', '1 2', (2 * 60_000) / 88], // 3/4, and the pickup is beat 3
      ['what-child-is-this', '1 2 3 4 5', (5 * 60_000) / 150], // 6/8, and the pickup is beat 6
    ].map(([id, numbers, ms]) =>
      check(`${id}: counts ${numbers} at the song's tempo`, landscape, async (tab) => {
        const count = await countIn(tab, id);
        assert.equal(count.numbers, numbers);
        assert.ok(Math.abs(count.took - ms) < 150, `${count.took} ms, not ${ms}`);
        assert.equal(count.left, false);
      }, { countOff: true }),
    ),
  );
  await check('the count-off only comes before the start, and can be stopped or skipped', landscape, async (tab) => {
    const number = tab.locator('.count');
    const button = (name) => tab.getByRole('button', { name, exact: true });
    await open(tab);
    await number.waitFor();
    assert.equal((await state(tab)).ms, 0, 'the song waits');
    await button('Pause').click();
    await number.waitFor({ state: 'detached', timeout: 500 });
    await tab.waitForTimeout(2500);
    assert.equal((await state(tab)).playing, false, 'stopped for good');

    await button('Play').click();
    await number.waitFor();
    await button('Count-off').click();
    await tab.waitForTimeout(300);
    assert.equal(await number.count(), 0);
    assert.ok((await state(tab)).playing, 'turning it off starts the song');

    await button('Count-off').click();
    await button('Pause').click();
    await button('Play').click();
    await tab.waitForTimeout(200);
    assert.equal(await number.count(), 0);
    assert.ok((await state(tab)).playing, 'no count in the middle of the song');

    await button('Pause').click();
    await button('Rewind').click();
    await tab.waitForTimeout(600);
    await button('Play').click();
    await number.waitFor();
    await tab.mouse.move(400, 200);
    for (let i = 0; i < 5; i++) await tab.mouse.wheel(0, 120);
    await tab.waitForTimeout(500);
    assert.equal(await number.count(), 0);
    const s = await state(tab);
    assert.ok(s.playing && s.ms > 1000, 'scrolling away plays from there');

    await tab.evaluate(() => { const v = document.querySelector('notare-viewer'); v.jumpTo({ ms: v.layout.timeline.totalMs - 200 }); });
    await button('Play').waitFor({ timeout: 3000 });
    await button('Play').click();
    await number.waitFor();
    assert.equal((await state(tab)).ms, 0, 'counted again after the end');
  }, { countOff: true });
  await check('a song without a tempo offers no count-off', landscape, async (tab) => {
    const score = JSON.parse(readFileSync(join(root, 'fixtures/morning-song.notare.json'), 'utf8'));
    delete score.sections[score.arrangement[0].sectionId].tempo;
    await tab.route('**/songs/**/*.notare', (route) => route.fulfill({ body: JSON.stringify(score) }));
    await open(tab);
    await tab.waitForTimeout(300);
    assert.ok((await state(tab)).playing);
    assert.equal(await tab.getByRole('button', { name: 'Count-off' }).count(), 0);
  }, { countOff: true });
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
