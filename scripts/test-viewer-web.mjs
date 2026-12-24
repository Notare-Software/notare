// Drives <notare-viewer> from @notare/viewer-core in headless Chromium:
// orientation, transpose, views, theme, play, pause, jump, tempo scale and
// auto-scroll. Build the package first (pnpm build:wasm && pnpm build).
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const root = fileURLToPath(new URL('..', import.meta.url));
const types = { '.js': 'text/javascript', '.wasm': 'application/wasm', '.woff2': 'font/woff2', '.json': 'application/json' };
const page = `<!doctype html><meta charset="utf-8">
<body style="margin:0"><notare-viewer id="v" style="height:100vh"></notare-viewer>
<script type="module">
  import '/packages/viewer-core/dist/element.js';
  const v = document.getElementById('v');
  window.events = [];
  for (const type of ['sectionChange', 'ended', 'error']) v.addEventListener(type, (e) => events.push([type, e.detail?.id ?? null]));
  window.load = async (name) => {
    v.score = await (await fetch('/fixtures/' + name + '.notare.json')).text();
  };
  window.ready = true;
</script>`;

const server = createServer((req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname));
  if (path === '/') return void res.writeHead(200, { 'content-type': 'text/html' }).end(page);
  try {
    res.writeHead(200, { 'content-type': types[extname(path)] ?? 'application/octet-stream' }).end(readFileSync(join(root, path)));
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch();
let failed = false;
async function check(name, fn) {
  try {
    await fn();
    console.log(`ok   ${name}`);
  } catch (error) {
    failed = true;
    console.log(`FAIL ${name}\n${error.stack ?? error}`);
  }
}

try {
  const tab = await browser.newPage({ viewport: { width: 390, height: 844 } });
  await tab.goto(`http://127.0.0.1:${server.address().port}/`);
  await tab.waitForFunction(() => window.ready === true);
  const state = () =>
    tab.evaluate(() => {
      const v = document.getElementById('v');
      return {
        mode: v.layout?.mode,
        lines: v.layout?.timeline.lines.length,
        height: v.layout?.displayList.height,
        width: v.layout?.displayList.width,
        position: v.position,
        playing: v.playing,
        scrollLeft: v.scrollLeft,
        scrollTop: v.scrollTop,
      };
    });
  const settle = () => tab.waitForTimeout(250);

  await tab.evaluate(() => window.load('harbor-lights'));
  await tab.waitForFunction(() => document.getElementById('v').layout !== null);

  await check('portrait phone wraps', async () => {
    const s = await state();
    assert.equal(s.mode, 'wrapped');
    assert.ok(s.lines > 1);
  });

  await check('rotating to landscape re-lays out as Panorama and keeps the time', async () => {
    await tab.evaluate(() => document.getElementById('v').jumpTo({ rehearsalMark: 'B' }));
    const before = (await state()).position;
    await tab.setViewportSize({ width: 844, height: 390 });
    await tab.waitForFunction(() => document.getElementById('v').layout?.mode === 'panorama');
    const after = await state();
    assert.equal(after.lines, 1);
    assert.equal(after.position.bar, before.bar);
    assert.equal(after.position.ms, before.ms);
  });

  await check('jumpTo glides to the target and emits sectionChange', async () => {
    await tab.evaluate(() => { window.events = []; document.getElementById('v').jumpTo({ section: 'a-verse2' }); });
    await tab.waitForTimeout(700);
    const s = await state();
    assert.deepEqual(await tab.evaluate(() => window.events), [['sectionChange', 'a-verse2']]);
    const x = s.position.x * (await tab.evaluate(() => document.getElementById('v').staffSpace)) - s.scrollLeft;
    assert.ok(Math.abs(x - 844 / 2) < 2, `target at ${x}px`);
    assert.equal(await tab.evaluate(() => document.getElementById('v').jumpTo({ bar: 9999 })), false);
  });

  await check('play scrolls forward with the tempo and pause stops it', async () => {
    await tab.evaluate(() => document.getElementById('v').jumpTo({ ms: 0 }));
    await tab.waitForTimeout(600);
    await tab.evaluate(() => document.getElementById('v').play());
    await tab.waitForTimeout(1000);
    const waiting = await state();
    assert.ok(waiting.playing);
    assert.ok(waiting.position.ms > 700 && waiting.position.ms < 2000, `ms ${waiting.position.ms}`);
    assert.equal(waiting.scrollLeft, 0, 'the view waits until the beat is halfway across');
    // Every frame of two seconds later in the song: the pace is the same throughout.
    const frames = await tab.evaluate(async () => {
      const v = document.getElementById('v');
      v.jumpTo({ rehearsalMark: 'B' });
      await new Promise((r) => setTimeout(r, 600));
      const seen = [];
      const end = performance.now() + 2000;
      while (performance.now() < end) {
        await new Promise(requestAnimationFrame);
        seen.push([v.position.ms, v.scrollLeft]);
      }
      return seen;
    });
    const [first, last] = [frames[0], frames.at(-1)];
    const pace = (last[1] - first[1]) / (last[0] - first[0]);
    assert.ok(pace > 0);
    for (const [ms, left] of frames) {
      const even = first[1] + pace * (ms - first[0]);
      assert.ok(Math.abs(left - even) < 3, `${left}px at ${ms} ms, evenly ${even}px`);
    }
    await tab.evaluate(() => document.getElementById('v').pause());
    const b = await state();
    await tab.waitForTimeout(400);
    const c = await state();
    assert.equal(c.playing, false);
    assert.equal(c.position.ms, b.position.ms);
  });

  await check('setTempoScale speeds playback up to the end', async () => {
    await tab.evaluate(() => {
      const v = document.getElementById('v');
      v.jumpTo({ ms: 0 });
      window.events = [];
      v.setTempoScale(40);
      v.play();
    });
    await tab.waitForFunction(() => window.events.some((e) => e[0] === 'ended'), null, { timeout: 5000 });
    const s = await state();
    assert.equal(s.playing, false);
    assert.deepEqual(
      (await tab.evaluate(() => window.events)).filter((e) => e[0] === 'sectionChange').map((e) => e[1]),
      ['a-verse1', 'a-bridge', 'a-verse2'],
    );
    await tab.evaluate(() => document.getElementById('v').setTempoScale(1));
  });

  await check('views and transpose re-lay out', async () => {
    const full = await state();
    await tab.evaluate(() => document.getElementById('v').setAttribute('target', 'v-horns'));
    await tab.waitForFunction((h) => document.getElementById('v').layout.displayList.height < h, full.height);
    await tab.evaluate(() => document.getElementById('v').setAttribute('transpose', '-2'));
    await tab.waitForFunction(() =>
      document.getElementById('v').layout.displayList.items.some((i) => i.kind === 'glyph' && i.codepoint === 0xe260),
    );
    await tab.evaluate(() => {
      const v = document.getElementById('v');
      v.removeAttribute('target');
      v.removeAttribute('transpose');
    });
  });

  await check('layout and zoom attributes', async () => {
    const before = await tab.evaluate(() => document.getElementById('v').staffSpace);
    await tab.evaluate(() => document.getElementById('v').setAttribute('zoom', '1.5'));
    await tab.waitForFunction((b) => document.getElementById('v').staffSpace > b * 1.4, before);
    await tab.evaluate(() => document.getElementById('v').setAttribute('layout', 'wrapped'));
    await tab.waitForFunction(() => document.getElementById('v').layout.mode === 'wrapped');
  });

  await check('Wrapped auto-scroll keeps the current line in the middle', async () => {
    await tab.evaluate(() => document.getElementById('v').jumpTo({ section: 'a-verse2' }));
    await tab.waitForTimeout(700);
    const s = await state();
    assert.equal(s.mode, 'wrapped');
    assert.ok(s.position.line > 0);
    const [top, end] = await tab.evaluate(() => {
      const v = document.getElementById('v');
      const line = v.layout.timeline.lines[v.position.line];
      return [line.top * v.staffSpace - v.scrollTop, v.scrollHeight - v.clientHeight];
    });
    assert.ok(s.scrollTop > 0);
    assert.ok(s.scrollTop >= end - 1 || (top > 0 && top <= 390 / 2 + 1), `line at ${top}px`);
  });

  await check('the cursor shows only when asked for', async () => {
    const cursor = () =>
      tab.evaluate(() => getComputedStyle(document.getElementById('v').shadowRoot.querySelector('.cursor')).display);
    assert.equal(await cursor(), 'none');
    await tab.evaluate(() => document.getElementById('v').setAttribute('show-cursor', ''));
    assert.equal(await cursor(), 'block');
    await tab.evaluate(() => document.getElementById('v').removeAttribute('show-cursor'));
  });

  await check('theme colours the page', async () => {
    await tab.evaluate(() => document.getElementById('v').setAttribute('theme', 'dark'));
    await settle();
    const bg = await tab.evaluate(() => getComputedStyle(document.getElementById('v')).backgroundColor);
    assert.equal(bg, 'rgb(30, 30, 36)');
  });

  await check('CSS custom properties override the theme', async () => {
    await tab.evaluate(() => document.getElementById('v').style.setProperty('--notare-page', 'rgb(1, 2, 3)'));
    await tab.evaluate(() => document.getElementById('v').setAttribute('theme', 'light'));
    await settle();
    const bg = await tab.evaluate(() => getComputedStyle(document.getElementById('v')).backgroundColor);
    assert.equal(bg, 'rgb(1, 2, 3)');
    await tab.evaluate(() => document.getElementById('v').style.removeProperty('--notare-page'));
  });

  await check('another score starts at its beginning, paused, even while playing', async () => {
    await tab.evaluate(() => {
      const v = document.getElementById('v');
      v.setAttribute('layout', 'panorama');
      v.jumpTo({ section: 'a-verse2' });
      v.play();
    });
    await tab.waitForTimeout(700);
    const before = await state();
    assert.ok(before.playing && before.scrollLeft > 0);
    await tab.evaluate(async () => {
      window.previous = document.getElementById('v').layout;
      await window.load('winter-roads');
    });
    await tab.waitForFunction(() => document.getElementById('v').layout !== window.previous);
    await settle();
    const after = await state();
    assert.equal(after.playing, false);
    assert.equal(after.position.ms, 0);
    assert.equal(after.scrollLeft, 0);
  });

  await check('a bad score emits error', async () => {
    await tab.evaluate(() => { window.events = []; document.getElementById('v').score = '{"format":"x"}'; });
    await tab.waitForFunction(() => window.events.some((e) => e[0] === 'error'));
  });

  await check('one instrument alone joins its long rests, unless they are turned off', async () => {
    await tab.evaluate(() => {
      const v = document.getElementById('v');
      v.setAttribute('layout', 'panorama');
      v.setAttribute('target', 'i-fl');
      return window.load('winter-roads');
    });
    await settle();
    const joined = await state();
    // A jump to a bar inside a rest.
    assert.ok(await tab.evaluate(() => document.getElementById('v').jumpTo({ bar: 4 })));
    assert.equal((await state()).position.bar, 4);
    await tab.evaluate(() => document.getElementById('v').setAttribute('multi-bar-rests', 'off'));
    await settle();
    assert.ok((await state()).width > 1.3 * joined.width);
  });
} finally {
  await browser.close();
  server.close();
}
process.exit(failed ? 1 : 0);
