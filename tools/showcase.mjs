#!/usr/bin/env node
// Screenshots the reader lab and writes a self-contained HTML showcase: each document in light
// and dark, images embedded as JPEG data URIs, each opening larger on click.
//
//   tools/build-web.sh
//   node tools/showcase.mjs --out <file.html> [--docs long-mixed,table-simple] [--title <text>]
//                           [--note <text>] [--view preview|stored] [--scroll <px>]
//
// Screenshots land in dist/shots/ too. Playwright comes from the environment (agent containers)
// or from `npm install playwright` in tools/.

import { createServer } from 'node:http';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const require = createRequire(join(root, 'tools', 'package.json'));
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const index = args.indexOf(`--${name}`);
  return index === -1 ? fallback : args[index + 1];
};
const docs = option('docs', 'long-mixed').split(',');
const views = option('view', 'preview').split(',');
const out = resolve(option('out', join(root, 'dist', 'showcase.html')));
const title = option('title', 'docrust-editor reader lab');
const note = option('note', '');
const scroll = Number(option('scroll', '0'));
const width = Number(option('width', '1100'));
const height = Number(option('height', '900'));

const web = join(root, 'dist', 'web');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const server = createServer((request, response) => {
  const path = join(web, new URL(request.url, 'http://x').pathname.replace(/^\/$/, '/index.html'));
  try {
    const body = readFileSync(path);
    response.writeHead(200, { 'content-type': types[extname(path)] ?? 'application/octet-stream' });
    response.end(body);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const base = `http://127.0.0.1:${server.address().port}/index.html`;

const shots = join(root, 'dist', 'shots');
mkdirSync(shots, { recursive: true });
const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader'] });
const figures = [];
for (const doc of docs) {
  for (const view of views) {
    const row = [];
    for (const theme of ['light', 'dark']) {
      const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
      await page.goto(`${base}?doc=${doc}&view=${view}&theme=${theme}`);
      await page.waitForTimeout(2500);
      if (scroll) {
        await page.mouse.move(width / 2, height / 2);
        await page.mouse.wheel(0, scroll);
        await page.waitForTimeout(600);
      }
      const name = `${doc}-${view}-${theme}`;
      const image = await page.screenshot({ type: 'jpeg', quality: 82 });
      writeFileSync(join(shots, `${name}.jpg`), image);
      row.push({ theme, src: `data:image/jpeg;base64,${image.toString('base64')}` });
      await page.close();
    }
    figures.push({ doc, view, row });
  }
}
await browser.close();
server.close();

const escape = (text) => text.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const html = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>${escape(title)}</title>
<style>
body{font:15px/1.5 system-ui,sans-serif;margin:0;padding:32px;background:#f6f7f9;color:#1d2330}
h1{font-size:22px;margin:0 0 4px} p.note{color:#555;max-width:880px;white-space:pre-line}
section{margin:28px 0} h2{font-size:16px;margin:0 0 10px}
.row{display:grid;grid-template-columns:1fr 1fr;gap:16px}
figure{margin:0} figcaption{font-size:13px;color:#666;margin-top:4px}
img{width:100%;border:1px solid #d5d9e0;border-radius:6px;cursor:zoom-in;display:block}
#box{position:fixed;inset:0;background:rgba(0,0,0,.8);display:none;align-items:center;justify-content:center;cursor:zoom-out}
#box img{max-width:96vw;max-height:96vh;width:auto;border:0}
</style></head><body>
<h1>${escape(title)}</h1><p class="note">${escape(note)}</p>
${figures.map(({ doc, view, row }) => `<section><h2>${escape(doc)} · ${view === 'stored' ? 'stored JSON written back' : 'preview'}</h2><div class="row">${row
  .map(({ theme, src }) => `<figure><img src="${src}" alt="${escape(doc)} ${theme}"><figcaption>${theme}</figcaption></figure>`)
  .join('')}</div></section>`).join('\n')}
<div id="box"><img alt=""></div>
<script>
const box=document.getElementById('box');
document.querySelectorAll('figure img').forEach(i=>i.onclick=()=>{box.firstElementChild.src=i.src;box.style.display='flex'});
box.onclick=()=>box.style.display='none';
</script></body></html>`;
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, html);
console.log(`wrote ${out} (${(html.length / 1024).toFixed(0)} KB)`);
