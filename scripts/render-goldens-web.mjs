// Renders every fixture score for every device in fixtures/goldens/devices.json
// in headless Chromium with @notare/viewer-core (the WebAssembly core plus the
// Canvas 2D painter), into target/goldens/web/<fixture>-<device>.png. Build the
// package first (pnpm build:wasm && pnpm build).
import { createServer } from 'node:http';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const root = fileURLToPath(new URL('..', import.meta.url));
const out = join(root, 'target/goldens/web');
mkdirSync(out, { recursive: true });

const types = { '.js': 'text/javascript', '.wasm': 'application/wasm', '.woff2': 'font/woff2', '.json': 'application/json', '.html': 'text/html' };
const page = `<!doctype html><meta charset="utf-8"><body style="margin:0"><canvas id="c"></canvas>
<script type="module">
  import { layoutScore, loadFonts, paintDisplayList } from '/packages/viewer-core/dist/index.js';
  window.render = async (name, target, device) => {
    await loadFonts();
    const score = await (await fetch('/fixtures/' + name + '.notare.json')).text();
    const layout = await layoutScore(score, { viewport: device.viewport, ...(target ? { target } : {}) });
    const list = layout.displayList;
    const s = layout.staffSpace * device.pixelRatio, c = document.getElementById('c');
    c.width = Math.round(list.width * s);
    c.height = Math.round(list.height * s);
    const ctx = c.getContext('2d');
    ctx.fillStyle = '#fff';
    ctx.fillRect(0, 0, c.width, c.height);
    paintDisplayList(ctx, list, { staffSpace: s });
    return c.toDataURL('image/png');
  };
  window.ready = true;
</script>`;

const server = createServer((req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname));
  if (path === '/') {
    res.writeHead(200, { 'content-type': 'text/html' }).end(page);
    return;
  }
  try {
    const body = readFileSync(join(root, path));
    res.writeHead(200, { 'content-type': types[extname(path)] ?? 'application/octet-stream' }).end(body);
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const url = `http://127.0.0.1:${server.address().port}/`;

const browser = await chromium.launch({
  // Vello draws glyphs unhinted. Chromium's default hinting depends on the
  // machine, so turn it off to get the same text on every runner.
  args: ['--font-render-hinting=none'],
});
try {
  const tab = await browser.newPage({ deviceScaleFactor: 1 });
  await tab.goto(url);
  await tab.waitForFunction(() => window.ready === true);
  console.log(`${browser.version()}, fonts:`, await tab.evaluate(async () => {
    const { loadFonts } = await import('/packages/viewer-core/dist/index.js');
    await loadFonts();
    return ['40px Bravura', '16px Inter', 'bold 16px Inter'].map((f) => `${f}=${document.fonts.check(f)}`).join(' ');
  }));
  const names = readdirSync(join(root, 'fixtures'))
    .filter((f) => f.endsWith('.notare.json'))
    .map((f) => f.replace('.notare.json', ''))
    .sort();
  const { devices, parts } = JSON.parse(readFileSync(join(root, 'fixtures/goldens/devices.json'), 'utf8'));
  // Each score, then the parts of it that are read alone.
  const targets = names.flatMap((name) => [
    [name, null, name],
    ...parts.filter((p) => p.fixture === name).map((p) => [name, p.target, `${name}-${p.target}`]),
  ]);
  for (const [name, target, file] of targets) {
    for (const device of devices) {
      const dataUrl = await tab.evaluate(([n, t, d]) => window.render(n, t, d), [name, target, device]);
      writeFileSync(join(out, `${file}-${device.name}.png`), Buffer.from(dataUrl.split(',')[1], 'base64'));
      console.log(`rendered ${file}-${device.name}.png`);
    }
  }
} finally {
  await browser.close();
  server.close();
}
