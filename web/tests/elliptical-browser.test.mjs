// Browser verification for listStyle="elliptical" contour geometry, lifecycle,
// accessibility, keyboard guards, RTL/Unicode/zoom, and prod/dev emission.
import { afterAll, beforeAll, expect, test } from 'bun:test';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { delimiter, join, resolve } from 'node:path';
import { spawn } from 'node:child_process';
import { chromium as exactChromium } from '../../tools/browser/launch.mjs';
import { webPublisher } from './support/browser.mjs';

const root = resolve(import.meta.dir, '../..');
let temp, server, base, chrome, ws, send, ev, frames, publisher;
const exceptions = [];

function listContract(count, { multi = false, unicode = false } = {}) {
  let s = `component App:\n  state selected = "Item-2"\n  action pick(item: string):\n    selected = item\n  view:\n    column width="100%" height="100%" background-color="-exact-grouped-background":\n      list listStyle="elliptical" cardInset=4 flex=1 min-height=0 testId="elist" aria-label="Items":\n`;
  if (multi) {
    s += `        section:\n          button press=pick("A1") testId="sec1-row-1" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Alpha One" color="-exact-label"\n          button press=pick("A2") aria-selected=true testId="sec1-row-2" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Alpha Two" color="-exact-label"\n        section:\n          button press=pick("B1") testId="sec2-row-1" min-height=44 width="100%" padding-inline=14 padding-block=10 box-sizing="border-box":\n            text "Beta Long Wrapping Label Inside Group Two" color="-exact-label"\n          button press=pick("B2") destructive=true testId="row-delete" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Delete Beta"\n`;
    return s;
  }
  s += `        section:\n`;
  for (let i = 1; i <= count; i++) {
    const isSel = i === 2;
    const isLong = i === 3 || (count >= 64 && i % 32 === 0);
    const isDel = i === count;
    const label = unicode && i === 3
      ? '日本語テスト العربية Long Pill'
      : isSel ? 'Item 2 (Selected)'
      : isLong ? `Long Wrapping Row ${i} Inside Pill`
      : isDel ? 'Delete Final Row'
      : `Row ${i}`;
    const attrs = [
      `press=pick("Item-${i}")`,
      isSel ? 'aria-selected=true' : '',
      isDel ? 'destructive=true' : '',
      `testId="${isDel ? 'row-delete' : `row-${i}`}"`,
      `min-height=44 width="100%" padding-inline=14 padding-block=${isLong ? 10 : 8} box-sizing="border-box"`,
    ].filter(Boolean).join(' ');
    s += `          button ${attrs}:\n            text "${label}"${isDel ? '' : ' color="-exact-label"'}\n`;
  }
  return s;
}

function publishFixture(name, source, dev = false) {
  const app = join(temp, `${name}-${dev ? 'dev' : 'prod'}-app`);
  const out = join(temp, `${name}-${dev ? 'dev' : 'prod'}-out`);
  mkdirSync(app, { recursive: true });
  writeFileSync(join(app, 'app.json'), JSON.stringify({ name, app: { id: `exact.ellip.${name}`, name } }));
  writeFileSync(join(app, 'app.contract'), source);
  const args = [publisher, '--static-web', 'build', app, '--out', out, '--json'];
  if (dev) args.push('--dev');
  const res = Bun.spawnSync(args, { cwd: root, stdout: 'pipe', stderr: 'inherit' });
  if (res.exitCode !== 0) throw new Error(`build ${name} failed: ${res.stdout.toString()}`);
  return readFileSync(join(out, 'index.html'), 'utf8');
}

function findHeadlessShell() {
  if (process.env.CHROME) {
    const info = exactChromium({ environment: process.env });
    if (!info.unavailable) return info.executable;
    throw new Error(info.unavailable);
  }
  try {
    const info = exactChromium({ environment: process.env });
    if (!info.unavailable) return info.executable;
  } catch {
    // node_modules/playwright-core absent; fall back to standard OS Playwright cache.
  }
  const cacheRoots = process.platform === 'darwin'
    ? [join(homedir(), 'Library', 'Caches', 'ms-playwright')]
    : process.platform === 'win32'
      ? [process.env.LOCALAPPDATA ? join(process.env.LOCALAPPDATA, 'ms-playwright') : '']
      : [join(homedir(), '.cache', 'ms-playwright')];
  const exeName = process.platform === 'win32' ? 'chrome-headless-shell.exe' : 'chrome-headless-shell';
  for (const rootDir of cacheRoots.filter(Boolean)) {
    if (!existsSync(rootDir)) continue;
    const dirs = readdirSync(rootDir).filter((d) => d.startsWith('chromium_headless_shell-')).sort().reverse();
    for (const d of dirs) {
      const sub = join(rootDir, d);
      for (const entry of readdirSync(sub)) {
        const candidate = join(sub, entry, exeName);
        if (existsSync(candidate)) return candidate;
      }
    }
  }
  const pathDirs = (process.env.PATH || '').split(delimiter).filter(Boolean);
  for (const name of ['chrome-headless-shell', 'chromium', 'google-chrome']) {
    for (const dir of pathDirs) {
      const candidate = join(dir, name);
      if (existsSync(candidate)) return candidate;
    }
  }
  throw new Error('Chromium executable unavailable; set CHROME or install Playwright Chromium.');
}

const fixtures = {};
beforeAll(async () => {
  temp = mkdtempSync(join(tmpdir(), 'exact-ellip-browser-'));
  publisher = webPublisher(process.env.EXACT_ELLIPTICAL_PUBLISHER);
  fixtures['/7'] = publishFixture('f7', listContract(7, { unicode: true }), false);
  fixtures['/multi'] = publishFixture('multi', listContract(0, { multi: true }), false);
  fixtures['/multi-dev'] = publishFixture('multi', listContract(0, { multi: true }), true);
  fixtures['/64'] = publishFixture('f64', listContract(64), false);
  fixtures['/64-dev'] = publishFixture('f64', listContract(64), true);
  fixtures['/512'] = publishFixture('f512', listContract(512), false);
  fixtures['/512-dev'] = publishFixture('f512', listContract(512), true);
  fixtures['/combined'] = publishFixture('combined', `component App:\n  state q = ""\n  state selected = "Item-1"\n  action pick(item: string):\n    selected = item\n  action clear():\n    q = ""\n  view:\n    column width="100%" height="100%" overflow-y="auto" background-color="-exact-grouped-background":\n      row contourChrome="bar" align-items="center" gap=6 testId="top-bar":\n        button press=pick("Back") aria-label="Back" testId="back-btn" min-width=28 min-height=28 padding=0:\n          text "<"\n        input type="search" value=q placeholder="Search" aria-label="Search" testId="search-input" flex=1 min-width=0 height=26 border-radius=13 box-sizing="border-box"\n      list listStyle="elliptical" cardInset=4 flex="none" testId="elist" aria-label="Items":\n        section:\n          button press=pick("Item-1") aria-selected=true testId="row-1" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Alpha One" color="-exact-label"\n          button press=pick("Item-2") testId="row-2" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Long Wrapping Row Inside Pill" color="-exact-label"\n          button press=pick("Item-3") testId="row-3" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Gamma Three" color="-exact-label"\n          button press=pick("Item-4") testId="row-4" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Delta Four" color="-exact-label"\n          button press=pick("Item-5") destructive=true testId="row-delete" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Delete Final Row"\n      button contourChrome="action" press=clear() testId="clear-filters" min-height=28 padding-inline=12:\n        text "Clear filters"\n`, false);
  fixtures['/chrome-only'] = publishFixture('chromeonly', `component App:\n  state q = ""\n  view:\n    column width="100%" height="100%" gap=6 background-color="-exact-grouped-background":\n      row contourChrome="header" testId="hdr" min-height=26 align-items="center":\n        text "Watch"\n      row contourChrome="search" testId="srch" min-height=26 align-items="center":\n        input type="search" value=q placeholder="Filter" aria-label="Filter" testId="filter-input" flex=1 min-width=0 height=26 border-radius=13 box-sizing="border-box"\n`, false);
  fixtures['/adaptive'] = publishFixture('adaptive', `component App:\n  state q = ""\n  state selected = "Item-1"\n  action pick(item: string):\n    selected = item\n  action clear():\n    q = ""\n  view:\n    column width="100%" height="100%" overflow-y="auto" background-color="-exact-grouped-background":\n      row contourChrome="adaptive-bar" align-items="center" gap=6 testId="top-bar":\n        button press=pick("Back") aria-label="Back" testId="back-btn" min-width=28 min-height=28 padding=0:\n          text "<"\n        input type="search" value=q placeholder="Search" aria-label="Search" testId="search-input" flex=1 min-width=0 height=26 border-radius=13 box-sizing="border-box"\n      list listStyle="adaptive-elliptical" cardInset=4 flex="none" testId="alist" aria-label="Items":\n        section:\n          button press=pick("Item-1") aria-selected=true testId="row-1" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Alpha One" color="-exact-label"\n          button press=pick("Item-2") testId="row-2" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Beta Two" color="-exact-label"\n          button press=pick("Item-3") testId="row-3" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Gamma Three" color="-exact-label"\n          button press=pick("Item-4") testId="row-4" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Delta Four" color="-exact-label"\n          button press=pick("Item-5") destructive=true testId="row-delete" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Delete Final Row"\n      button contourChrome="adaptive-action" press=clear() testId="clear-filters" min-height=28 padding-inline=12:\n        text "Clear filters"\n`, false);
  fixtures['/agy029'] = publishFixture('agy029', `component App:\n  state q = ""\n  action setQ(v: string):\n    q = v\n  action clear():\n    q = ""\n  view:\n    column width="100%" height="100%" overflow-y="auto" background-color="-exact-grouped-background" testId="outer-sc":\n      row contourChrome="adaptive-search" align-items="center" gap=6 width="100%" height=28 testId="search-bar" box-sizing="border-box":\n        button press=clear() aria-label="Back" testId="back-btn" min-width=28 min-height=28 padding=0:\n          text "<"\n        input type="search" value=q input=setQ placeholder="Search" aria-label="Search" testId="search-input" flex=1 min-width=0 height=26 border-radius=13 box-sizing="border-box"\n      column padding-left=24 padding-right=0 width="100%" box-sizing="border-box":\n        row contourChrome="adaptive-header" testId="padded-hdr" min-height=24 align-items="center":\n          text "Title"\n        button contourChrome="adaptive-action" press=clear() testId="padded-action" min-height=28 padding-inline=12:\n          text "Clear"\n      list listStyle="adaptive-elliptical" cardInset=4 flex="none" height=91 overflow-y="auto" testId="alist" aria-label="Items":\n        section:\n          button testId="row-1" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Alpha"\n`, false);
  fixtures['/agy031'] = publishFixture('agy031', `component App:\n  state title = "Graphics"\n  action noop():\n    title = title\n  view:\n    column width="100%" height="100%" overflow-y="auto" background-color="-exact-grouped-background":\n      row contourChrome="adaptive-bar" align-items="center" justify-content="space-between" width="100%" height=32 testId="title-bar" box-sizing="border-box":\n        button press=noop() aria-label="Back" testId="nav-back" width=32 min-width=32 height=32 flex-shrink=0 padding=0:\n          text "<"\n        text title role="heading" aria-level=1 testId="nav-title" font-size=16 font-weight=600 white-space="nowrap" overflow="hidden" text-overflow="ellipsis" text-align="center" flex=1 min-width=0\n        view width=32 height=32 flex-shrink=0 aria-hidden=true\n      list listStyle="adaptive-elliptical" cardInset=4 flex="none" testId="glist" aria-label="Settings":\n        section:\n          button press=noop() testId="g-row-1" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Renderer"\n`, false);
  fixtures['/agy033'] = publishFixture('agy033', `component App:\n  state q = ""\n  action setQ(v: string):\n    q = v\n  action clear():\n    q = ""\n  view:\n    column width="100%" height="100%" overflow-y="auto" background-color="-exact-grouped-background":\n      row contourChrome="adaptive-search" align-items="center" gap=6 width="100%" height=28 testId="search-bar" box-sizing="border-box":\n        button press=clear() aria-label="Back" testId="back-btn" width=28 min-width=28 height=28 flex-shrink=0 padding=0:\n          text "<"\n        row flex=1 min-width=0 height=26 align-items="center" box-sizing="border-box" testId="input-wrap":\n          input type="search" value=q input=setQ placeholder="Search" aria-label="Search" testId="search-input" flex=1 min-width=0 height=26 border-radius=13 box-sizing="border-box"\n      list listStyle="adaptive-elliptical" cardInset=4 flex="none" testId="slist" aria-label="Items":\n        section:\n          button press=clear() testId="s-row-1" min-height=44 width="100%" padding-inline=14 padding-block=8 box-sizing="border-box":\n            text "Alpha"\n`, false);
  server = Bun.serve({
    hostname: '127.0.0.1',
    port: 0,
    fetch(req) {
      const u = new URL(req.url);
      const html = fixtures[u.pathname];
      if (!html) return new Response('not found', { status: 404 });
      return new Response(html, { headers: { 'Content-Type': 'text/html; charset=utf-8' } });
    },
  });
  base = `http://127.0.0.1:${server.port}`;
  const cdpPort = 19700 + Math.floor(Math.random() * 200);
  chrome = spawn(findHeadlessShell(), [
    `--remote-debugging-port=${cdpPort}`, '--no-first-run', '--no-default-browser-check',
    '--disable-background-networking', '--disable-component-update', '--disable-sync',
    '--mute-audio', '--use-gl=angle', '--use-angle=swiftshader', 'about:blank',
  ], { stdio: 'ignore' });
  let targets;
  for (let i = 0; i < 80; i++) {
    try { const r = await fetch(`http://127.0.0.1:${cdpPort}/json/list`); if (r.ok) { targets = await r.json(); break; } } catch {}
    await new Promise((r) => setTimeout(r, 100));
  }
  const target = targets.find((t) => t.type === 'page') || targets[0];
  ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.addEventListener('open', res, { once: true }); ws.addEventListener('error', rej, { once: true }); });
  let seq = 0;
  const pending = new Map();
  ws.addEventListener('message', (e) => {
    const m = JSON.parse(e.data);
    if (m.method === 'Runtime.exceptionThrown') exceptions.push(m.params?.exceptionDetails?.text || 'exception');
    if (m.id && pending.has(m.id)) {
      const { res, rej } = pending.get(m.id); pending.delete(m.id);
      if (m.error) rej(new Error(JSON.stringify(m.error))); else res(m.result);
    }
  });
  send = (method, params = {}) => {
    const id = ++seq;
    ws.send(JSON.stringify({ id, method, params }));
    return new Promise((res, rej) => pending.set(id, { res, rej }));
  };
  ev = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  frames = (n = 4) => ev(`new Promise(r=>{let i=0;const f=()=>++i>=${n}?r():requestAnimationFrame(f);requestAnimationFrame(f)})`);
  await send('Page.enable');
  await send('Runtime.enable');
}, 120000);

afterAll(async () => {
  ws?.close();
  chrome?.kill();
  server?.stop();
  if (temp) rmSync(temp, { recursive: true, force: true });
});

async function open(path, { w, h, shape, chin = 0, cornerR = 0, reduced = false, dark = false, forcedColors = false, dir = 'ltr', zoom = 1 } = {}) {
  await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 2, mobile: true });
  await send('Emulation.setEmulatedMedia', {
    features: [
      { name: 'prefers-reduced-motion', value: reduced ? 'reduce' : 'no-preference' },
      { name: 'prefers-color-scheme', value: dark ? 'dark' : 'light' },
      { name: 'forced-colors', value: forcedColors ? 'active' : 'none' },
    ],
  });
  await send('Page.navigate', { url: `${base}${path}` });
  await frames(4);
  await ev(`(() => {
    document.documentElement.dir = ${JSON.stringify(dir)};
    document.documentElement.style.background = '#111114';
    document.documentElement.style.overflow = 'hidden';
    ${zoom !== 1 ? `document.documentElement.style.fontSize = '${zoom * 100}%';` : ''}
    const b = document.body;
    b.style.width = '${w}px'; b.style.height = '${h}px'; b.style.margin = '0'; b.style.overflow = 'hidden';
    if (${JSON.stringify(shape)} !== 'none') {
      b.setAttribute('data-exact-display-shape', ${JSON.stringify(shape)});
      b.setAttribute('data-exact-display-shape-source', 'diagnostic');
      b.style.setProperty('--exact-display-safe-margin', '4px');
      ${chin > 0 ? `b.style.setProperty('--exact-display-chin', '${chin}px');` : ''}
      ${cornerR > 0 ? `b.style.setProperty('--exact-display-corner-radius', '${cornerR}px');` : ''}
    } else b.removeAttribute('data-exact-display-shape');
  })()`);
  await frames(5);
}

async function auditRow(shape, w, h, testId, { chin = 0, cornerR = 0 } = {}) {
  return ev(`(() => {
    const l = document.querySelector('[data-exact-list-style="elliptical"]');
    const btn = l.querySelector('[data-testid="${testId}"]');
    const r = btn.getBoundingClientRect();
    const pr = Math.min(16, r.height / 2);
    const cx = ${w}/2, cy = ${h}/2, rad = Math.min(${w},${h})/2;
    const fv = r.top >= 3.5 && r.bottom <= ${h - chin - 4} + 0.5;
    let pillOk = true;
    for (const [x,y] of [[r.left+pr,r.top+pr],[r.right-pr,r.top+pr],[r.left+pr,r.bottom-pr],[r.right-pr,r.bottom-pr]]) {
      if (${JSON.stringify(shape)} === 'round' || ${JSON.stringify(shape)} === 'flat-tire') {
        if (Math.hypot(x-cx,y-cy)+pr > rad - 4 + 0.8) pillOk = false;
        if (${JSON.stringify(shape)} === 'flat-tire' && r.bottom > ${h - chin - 4} + 0.8) pillOk = false;
      } else if (${JSON.stringify(shape)} === 'rounded-rect') {
        const cr = ${cornerR};
        const dx = x<cr?cr-x:x>${w}-cr?x-(${w}-cr):0, dy = y<cr?cr-y:y>${h}-cr?y-(${h}-cr):0;
        if (dx>0 && dy>0 && Math.hypot(dx,dy)+pr > cr - 4 + 0.8) pillOk = false;
      }
    }
    const hit = document.elementFromPoint(r.left + r.width/2, Math.max(2, Math.min(${h}-2, r.top + r.height/2)));
    const dead = {};
    if (${JSON.stringify(shape)} === 'round' || ${JSON.stringify(shape)} === 'flat-tire') {
      for (const [px,py] of [[4,4],[${w}-4,4],[4,${h}-4],[${w}-4,${h}-4]]) dead[px+'_'+py] = document.elementFromPoint(px,py)?.tagName;
    }
    if (${JSON.stringify(shape)} === 'flat-tire' && ${chin}>0) dead.chin = document.elementFromPoint(${w}/2, ${h}-Math.floor(${chin}/2))?.tagName;
    return { t:+r.top.toFixed(1), b:+r.bottom.toFixed(1), w:+r.width.toFixed(1), h:+r.height.toFixed(1), fv, pillOk, hitOk: hit===btn||btn.contains(hit), dead, scrollTop:Math.round(l.scrollTop), maxScroll:Math.round(l.scrollHeight-l.clientHeight), hasDevStats: l.dataset.exactContourVisits !== undefined };
  })()`);
}

test('non-elliptical emits 0 bytes, dev emits counters, unsupported listStyle and non-Web fail closed', () => {
  const devHtml = fixtures['/multi-dev'];
  expect(devHtml.includes('exactContourVisits')).toBe(true);
  expect(devHtml.includes('/*dev*/')).toBe(false);
  expect(devHtml.includes('/*end*/')).toBe(false);

  const plainHtml = publishFixture('plain', `component App:\n  view:\n    column:\n      list listStyle="inset-grouped":\n        section:\n          button min-height=44 width="100%":\n            text "Plain"\n`, false);
  expect(plainHtml.includes('exactContourBound')).toBe(false);
  expect(plainHtml.includes('data-exact-display-shape')).toBe(false);
  expect(plainHtml.includes('data-exact-contour-chrome')).toBe(false);
  expect(plainHtml.includes('function readSpec')).toBe(false);

  const badApp = join(temp, 'bad-style-app');
  const badOut = join(temp, 'bad-style-out');
  mkdirSync(badApp, { recursive: true });
  writeFileSync(join(badApp, 'app.json'), JSON.stringify({ name: 'Bad', app: { id: 'exact.bad', name: 'Bad' } }));
  writeFileSync(join(badApp, 'app.contract'), `component App:\n  view:\n    column:\n      list listStyle="hexagon":\n        section:\n          button:\n            text "X"\n`);
  const badRes = Bun.spawnSync([publisher, '--static-web', 'build', badApp, '--out', badOut, '--json'], { cwd: root, stdout: 'pipe', stderr: 'pipe' });
  expect(badRes.exitCode).not.toBe(0);

  for (const [bname, bsrc] of [
    ['bad-chrome-word', `component App:\n  view:\n    column:\n      row contourChrome="floating":\n        text "Bad"\n`],
    ['bad-chrome-adaptive', `component App:\n  view:\n    column:\n      row contourChrome="adaptive-floating":\n        text "Bad"\n`],
    ['bad-chrome-dyn', `component App:\n  state role = "bar"\n  view:\n    column:\n      row contourChrome=role:\n        text "Bad"\n`],
    ['bad-list-adaptive', `component App:\n  view:\n    column:\n      list listStyle="adaptive-hexagon":\n        section:\n          button:\n            text "Bad"\n`],
  ]) {
    const dApp = join(temp, `${bname}-app`);
    const dOut = join(temp, `${bname}-out`);
    mkdirSync(dApp, { recursive: true });
    writeFileSync(join(dApp, 'app.json'), JSON.stringify({ name: bname, app: { id: `exact.${bname}`, name: bname } }));
    writeFileSync(join(dApp, 'app.contract'), bsrc);
    expect(Bun.spawnSync([publisher, '--static-web', 'build', dApp, '--out', dOut, '--json'], { cwd: root, stdout: 'pipe', stderr: 'pipe' }).exitCode, bname).not.toBe(0);
    expect(Bun.spawnSync([publisher, 'check', 'web', join(dApp, 'app.contract')], { cwd: root, stdout: 'pipe', stderr: 'pipe' }).exitCode, `check ${bname}`).not.toBe(0);
  }

  const multiContract = join(temp, 'multi-prod-app/app.contract');
  for (const [host, want] of [['web', 0], ['ios', 1], ['macos', 1], ['android', 1], ['linux', 1], ['windows', 2]]) {
    const r = Bun.spawnSync([publisher, 'check', host, multiContract], { cwd: root, stdout: 'pipe', stderr: 'pipe' });
    expect(r.exitCode, `host ${host}`).toBe(want);
  }
  const chromeContract = join(temp, 'chromeonly-prod-app/app.contract');
  for (const [host, want] of [['web', 0], ['ios', 1], ['macos', 1], ['android', 1], ['linux', 1], ['windows', 2]]) {
    const r = Bun.spawnSync([publisher, 'check', host, chromeContract], { cwd: root, stdout: 'pipe', stderr: 'pipe' });
    expect(r.exitCode, `chrome host ${host}`).toBe(want);
  }
  const adaptiveContract = join(temp, 'adaptive-prod-app/app.contract');
  for (const [host, want] of [['web', 0], ['ios', 0], ['macos', 0], ['android', 0], ['linux', 0], ['windows', 2]]) {
    const r = Bun.spawnSync([publisher, 'check', host, adaptiveContract], { cwd: root, stdout: 'pipe', stderr: 'pipe' });
    expect(r.exitCode, `adaptive host ${host}: ${r.stdout.toString()} ${r.stderr.toString()}`).toBe(want);
  }
});

test('prod script parses cleanly and exposes zero dev stats', async () => {
  const html = fixtures['/7'];
  const s = html.indexOf('<script>') + 8;
  const e = html.indexOf('</script>', s);
  const js = html.slice(s, e);
  // Shared contour-shared.js + elliptical.js + scroll-owner + style-rebase + attribute lifecycle.
  expect(js.length).toBeLessThanOrEqual(19000);
  expect(js.includes('/*dev*/')).toBe(false);
  expect(js.includes('/*end*/')).toBe(false);
  expect(js.includes('st.stats')).toBe(false);
  expect((js.match(/function readSpec\(/g) || []).length).toBe(1);
  expect(() => new Function(js)).not.toThrow();
  await open('/7', { w: 192, h: 192, shape: 'round' });
  const r = await auditRow('round', 192, 192, 'row-1');
  expect(r.hasDevStats).toBe(false);
  expect(r.fv && r.pillOk && r.hitOk).toBe(true);
});

test('single End scroll and keyboard End/Home settle last row fully visible across shapes', async () => {
  for (const [path, w, h, shape, chin, cornerR] of [
    ['/7', 192, 192, 'round', 0, 0],
    ['/multi', 192, 192, 'round', 0, 0],
    ['/64', 192, 192, 'round', 0, 0],
    ['/512', 192, 192, 'round', 0, 0],
    ['/64', 227, 227, 'round', 0, 0],
    ['/64', 240, 240, 'flat-tire', 22, 0],
    ['/64', 184, 224, 'rounded-rect', 0, 32],
  ]) {
    await open(path, { w, h, shape, chin, cornerR });
    await ev(`(() => { const l=document.querySelector('[data-exact-list-style="elliptical"]'); l.scrollTop=l.scrollHeight; })()`);
    await frames(5);
    const r = await auditRow(shape, w, h, 'row-delete', { chin, cornerR });
    expect(r.fv, `${path} ${shape} ${w}x${h}`).toBe(true);
    expect(r.pillOk, `${path} ${shape} ${w}x${h}`).toBe(true);
    expect(r.hitOk, `${path} ${shape} ${w}x${h}`).toBe(true);
    expect(r.scrollTop).toBe(r.maxScroll);
    for (const v of Object.values(r.dead)) expect(v).toBe('HTML');
  }
  await open('/64', { w: 192, h: 192, shape: 'round' });
  await ev(`(() => { const l=document.querySelector('[data-exact-list-style="elliptical"]'); l.tabIndex=0; l.focus(); })()`);
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'End', code: 'End', windowsVirtualKeyCode: 35 });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'End', code: 'End', windowsVirtualKeyCode: 35 });
  await frames(5);
  const kbEnd = await auditRow('round', 192, 192, 'row-delete');
  expect(kbEnd.fv && kbEnd.pillOk && kbEnd.hitOk).toBe(true);
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Home', code: 'Home', windowsVirtualKeyCode: 36 });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Home', code: 'Home', windowsVirtualKeyCode: 36 });
  await frames(5);
  const kbHome = await auditRow('round', 192, 192, 'row-1');
  expect(kbHome.fv && kbHome.pillOk && kbHome.hitOk && kbHome.scrollTop === 0).toBe(true);
});

test('keyboard handler guards defaultPrevented, inputs, nested scrollers, and shared scroller', async () => {
  await open('/64', { w: 192, h: 192, shape: 'round' });
  const res = await ev(`(async () => {
    const wait=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
    const l=document.querySelector('[data-exact-list-style="elliptical"]');
    l.tabIndex=0; l.focus(); l.scrollTop=0; await wait();
    // 1. defaultPrevented End event must NOT force-scroll.
    const dp=new KeyboardEvent('keydown',{key:'End',bubbles:true,cancelable:true});
    dp.preventDefault(); l.dispatchEvent(dp); await wait();
    const stAfterDP=l.scrollTop;
    // 2. input / contentEditable End must NOT force-scroll.
    const inp=document.createElement('input'); l.firstElementChild.prepend(inp);
    inp.focus(); inp.dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true,cancelable:true})); await wait();
    const stAfterInput=l.scrollTop; inp.remove();
    const ce=document.createElement('div'); ce.contentEditable='true'; l.firstElementChild.prepend(ce);
    ce.focus(); ce.dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true,cancelable:true})); await wait();
    const stAfterCE=l.scrollTop; ce.remove();
    // 3. nested scroll region End must NOT force-scroll outer list.
    // Mount inside the card (not as a direct section>div card child, which carries overflow:visible!important).
    const card=l.firstElementChild.firstElementChild;
    const ns=document.createElement('div'); ns.style.cssText='height:40px;overflow-y:auto;';
    const inner=document.createElement('div'); inner.style.cssText='height:200px;'; ns.appendChild(inner);
    card.prepend(ns);
    const nsIsScroller=getComputedStyle(ns).overflowY==='auto'&&ns.scrollHeight>ns.clientHeight;
    inner.dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true,cancelable:true})); await wait();
    const stAfterNested=l.scrollTop; ns.remove();
    // 4. unrelated key must NOT scroll.
    l.focus(); l.dispatchEvent(new KeyboardEvent('keydown',{key:'a',bubbles:true,cancelable:true})); await wait();
    const stAfterOther=l.scrollTop;
    return { stAfterDP, stAfterInput, stAfterCE, nsIsScroller, stAfterNested, stAfterOther };
  })()`);
  expect(res).toEqual({ stAfterDP: 0, stAfterInput: 0, stAfterCE: 0, nsIsScroller: true, stAfterNested: 0, stAfterOther: 0 });
});

test('observers, section reorder, reparenting, 10x teardown, and bounded steady scroll', async () => {
  await open('/multi-dev', { w: 192, h: 192, shape: 'round' });
  await ev(`(() => { const s=document.createElement('style'); s.textContent='.hide-it{display:none!important}'; document.head.appendChild(s); })()`);
  for (const [on, off] of [
    [`el.classList.add('hide-it')`, `el.classList.remove('hide-it')`],
    [`el.setAttribute('inert','')`, `el.removeAttribute('inert')`],
    [`el.setAttribute('aria-hidden','true')`, `el.removeAttribute('aria-hidden')`],
    [`el.hidden=true`, `el.hidden=false`],
    [`el.style.display='none'`, `el.style.display=''`],
  ]) {
    const before = Number(await ev(`document.querySelector('[data-exact-list-style="elliptical"]').dataset.exactContourReindex`));
    await ev(`(() => { const el=document.querySelector('[data-testid="sec1-row-2"]'); ${on}; })()`);
    await frames(4);
    const hide = await ev(`(() => { const el=document.querySelector('[data-testid="sec1-row-2"]'); const l=document.querySelector('[data-exact-list-style="elliptical"]'); return { w:el.style.width, ri:Number(l.dataset.exactContourReindex) }; })()`);
    expect(hide.ri - before).toBeGreaterThanOrEqual(1);
    expect(hide.w).toBe('100%');
    await ev(`(() => { const el=document.querySelector('[data-testid="sec1-row-2"]'); ${off}; })()`);
    await frames(4);
  }
  const life = await ev(`(async () => {
    const wait=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
    const l=document.querySelector('[data-exact-list-style="elliptical"]');
    const secs=l.querySelectorAll(':scope > section');
    l.insertBefore(secs[1], secs[0]); await wait();
    const sAfter=l.querySelectorAll(':scope > section');
    const secOk=sAfter[0].style.paddingTop==='19px'&&sAfter[1].style.paddingTop==='0px';
    const tpl=l.cloneNode(true); delete tpl.dataset.exactContourBound;
    l.remove(); await wait();
    let ok10=true;
    for (let i=0;i<10;i++) {
      const c=tpl.cloneNode(true); document.body.firstElementChild.appendChild(c); await wait();
      if (c.dataset.exactContourBound!=='1') ok10=false;
      c.remove(); await wait();
      if (document.body.style.clipPath!==''||document.body.getAttribute('data-exact-clip-applied')!==null) ok10=false;
    }
    return { secOk, ok10 };
  })()`);
  expect(life).toEqual({ secOk: true, ok10: true });

  await open('/512-dev', { w: 192, h: 192, shape: 'round' });
  const bench = await ev(`(async () => {
    const l=document.querySelector('[data-exact-list-style="elliptical"]');
    const maxS=l.scrollHeight-l.clientHeight;
    const d=()=>({u:+l.dataset.exactContourUpdates,ri:+l.dataset.exactContourReindex,q:+l.dataset.exactContourQsa});
    const a=d();
    for (let i=1;i<=10;i++) { l.scrollTop=Math.round(maxS*i/10); await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))); }
    const b=d();
    await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>requestAnimationFrame(r))));
    const c=d();
    return { ri:b.ri-a.ri, qsa:b.q-a.q, drift:c.u-b.u };
  })()`);
  expect(bench).toEqual({ ri: 0, qsa: 0, drift: 0 });
});

test('reduced motion, dark, forced-colors, RTL, Unicode, 200% zoom, and rect fallback', async () => {
  await open('/7', { w: 192, h: 192, shape: 'round', reduced: true, dark: true, forcedColors: true, dir: 'rtl' });
  const r = await auditRow('round', 192, 192, 'row-1');
  expect(r.fv && r.pillOk && r.hitOk).toBe(true);
  const a11y = await ev(`(() => {
    const b=document.querySelector('[data-testid="row-2"]');
    const u=document.querySelector('[data-testid="row-3"]');
    return { dir:document.documentElement.dir, sel:b.getAttribute('aria-selected'), text:u.textContent.trim() };
  })()`);
  expect(a11y.dir).toBe('rtl');
  expect(a11y.sel).toBe('true');
  expect(a11y.text).toContain('日本語テスト العربية');

  await open('/7', { w: 192, h: 192, shape: 'round', zoom: 2 });
  const z = await auditRow('round', 192, 192, 'row-1');
  expect(z.h).toBeGreaterThanOrEqual(44);
  expect(z.hitOk).toBe(true);

  await open('/7', { w: 184, h: 224, shape: 'none' });
  const rect = await ev(`(() => { const l=document.querySelector('[data-exact-list-style="elliptical"]'); return { clip:document.body.style.clipPath, sb:getComputedStyle(l).scrollbarWidth, active:l.dataset.exactContourActive||null }; })()`);
  expect(rect).toEqual({ clip: '', sb: 'auto', active: null });
  expect(exceptions).toEqual([]);
});

test('strict provenance and finite geometry bounds fail closed to tappable rectangle', async () => {
  await open('/7', { w: 192, h: 192, shape: 'round' });
  // Negative provenance: missing, unknown, and invalid shape must NOT mask or contour.
  for (const [shape, source] of [
    ['round', null],
    ['round', 'ua'],
    ['round', 'auto'],
    ['hexagon', 'diagnostic'],
  ]) {
    const res = await ev(`(async () => {
      const w=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>requestAnimationFrame(r))));
      const b=document.body;
      b.setAttribute('data-exact-display-shape', ${JSON.stringify(shape)});
      if (${JSON.stringify(source)}===null) b.removeAttribute('data-exact-display-shape-source');
      else b.setAttribute('data-exact-display-shape-source', ${JSON.stringify(source)});
      await w();
      const l=document.querySelector('[data-exact-list-style="elliptical"]');
      const btn=document.querySelector('[data-testid="row-1"]');
      const r=btn.getBoundingClientRect();
      const hit=document.elementFromPoint(r.left+r.width/2, r.top+r.height/2);
      return { clip:b.style.clipPath, active:l.dataset.exactContourActive||null, sb:getComputedStyle(l).scrollbarWidth, hitOk:hit===btn||btn.contains(hit), w:btn.style.width };
    })()`);
    expect(res).toEqual({ clip: '', active: null, sb: 'auto', hitOk: true, w: '100%' });
  }
  // Negative extreme / invalid geometry inputs restore tappable rectangle, then valid re-activates.
  await ev(`(() => { const b=document.body; b.setAttribute('data-exact-display-shape','flat-tire'); b.setAttribute('data-exact-display-shape-source','host'); })()`);
  for (const [prop, val] of [
    ['--exact-display-chin', '999px'],
    ['--exact-display-chin', '-20px'],
    ['--exact-display-rx', 'bogus'],
    ['--exact-display-rx', '999999px'],
    ['--exact-display-cx', '-50px'],
    ['--exact-display-corner-radius', '-10px'],
  ]) {
    const res = await ev(`(async () => {
      const w=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>requestAnimationFrame(r))));
      const b=document.body;
      b.setAttribute('data-exact-display-shape', ${prop.includes('corner-radius') ? "'rounded-rect'" : "'flat-tire'"});
      b.style.setProperty(${JSON.stringify(prop)}, ${JSON.stringify(val)});
      await w();
      const l=document.querySelector('[data-exact-list-style="elliptical"]');
      const btn=document.querySelector('[data-testid="row-1"]');
      const r=btn.getBoundingClientRect();
      const hit=document.elementFromPoint(r.left+r.width/2, r.top+r.height/2);
      const fallbackClip=b.style.clipPath;
      const fallbackActive=l.dataset.exactContourActive||null;
      b.style.removeProperty(${JSON.stringify(prop)});
      await w();
      const restoredActive=l.dataset.exactContourActive||null;
      return { fallbackClip, fallbackActive, hitOk:hit===btn||btn.contains(hit), restoredActive };
    })()`);
    expect(res.fallbackClip).toBe('');
    expect(res.fallbackActive).toBeNull();
    expect(res.hitOk).toBe(true);
    expect(res.restoredActive).not.toBeNull();
  }
  // Tiny viewport (40x40) falls back cleanly to tappable rectangle.
  await open('/7', { w: 40, h: 40, shape: 'round' });
  const tiny = await ev(`(() => { const l=document.querySelector('[data-exact-list-style="elliptical"]'); return { clip:document.body.style.clipPath, active:l.dataset.exactContourActive||null, btnW:document.querySelector('[data-testid="row-1"]').style.width }; })()`);
  expect(tiny).toEqual({ clip: '', active: null, btnW: '100%' });
});

test('two elliptical lists sharing one scroller preserve End/Home ownership and teardown', async () => {
  await open('/64', { w: 192, h: 192, shape: 'round' });
  const res = await ev(`(async () => {
    const w=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>requestAnimationFrame(r))));
    const listA=document.querySelector('[data-exact-list-style="elliptical"]');
    // Build a shared parent scroller wrapping listA, an unrelated button, and listB.
    const sc=document.createElement('div');
    sc.tabIndex=0;
    sc.style.cssText='height:192px;overflow-y:auto;display:flex;flex-direction:column;';
    const unrelated=document.createElement('button');
    unrelated.type='button'; unrelated.textContent='Outside'; unrelated.id='outside-btn';
    const listB=listA.cloneNode(true);
    listB.id='list-B'; listB.style.overflowY='visible'; listB.style.flex='none';
    delete listB.dataset.exactContourBound;
    listA.style.overflowY='visible'; listA.style.flex='none';
    listA.parentElement.appendChild(sc);
    sc.appendChild(unrelated);
    sc.appendChild(listA);
    sc.appendChild(listB);
    await w();
    const bothBound=listA.dataset.exactContourBound==='1'&&listB.dataset.exactContourBound==='1';
    // Unrelated control outside both lists must NOT trigger force-scroll.
    sc.scrollTop=0; unrelated.focus();
    const evUnrel=new KeyboardEvent('keydown',{key:'End',bubbles:true,cancelable:true});
    unrelated.dispatchEvent(evUnrel); await w();
    const unrelatedPrevented=evUnrel.defaultPrevented;
    const stAfterUnrel=sc.scrollTop;
    // Focus inside listB -> End pins shared scroller to bottom.
    const bRow=listB.querySelector('[data-testid="row-1"]'); bRow.focus();
    bRow.dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true,cancelable:true})); await w();
    const stAfterBEnd=sc.scrollTop;
    const maxAtEnd=Math.round(sc.scrollHeight-sc.clientHeight);
    // Home inside listA -> returns to 0.
    const aRow=listA.querySelector('[data-testid="row-1"]'); aRow.focus();
    aRow.dispatchEvent(new KeyboardEvent('keydown',{key:'Home',bubbles:true,cancelable:true})); await w();
    const stAfterAHome=sc.scrollTop;
    // Removing listA preserves shared shapeEl clip-path while listB lives.
    listA.remove(); await w();
    const clipAfterA=document.body.style.clipPath;
    // listB now owns shared scroller when focused directly on sc.
    sc.focus();
    sc.dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true,cancelable:true})); await w();
    const stAfterBOwn=sc.scrollTop;
    // Removing listB restores original clip-path.
    listB.remove(); await w();
    const clipAfterB=document.body.style.clipPath;
    return { bothBound, unrelatedPrevented, stAfterUnrel, reachedEnd:Math.abs(stAfterBEnd-maxAtEnd)<=2, stAfterAHome, clipPreservedAfterA:clipAfterA.startsWith('circle('), bOwnedEnd:stAfterBOwn>0, clipAfterB };
  })()`);
  expect(res).toEqual({
    bothBound: true,
    unrelatedPrevented: false,
    stAfterUnrel: 0,
    reachedEnd: true,
    stAfterAHome: 0,
    clipPreservedAfterA: true,
    bOwnedEnd: true,
    clipAfterB: '',
  });
});

test('content-sized overflow list follows actual parent wheel and touch, then rebinds a bounded port', async () => {
  await open('/64-dev', { w: 192, h: 192, shape: 'round' });
  await ev(`(() => {
    const list=document.querySelector('[data-exact-list-style="elliptical"]');
    const sc=document.createElement('div');
    sc.id='actual-port'; sc.tabIndex=0;
    sc.style.cssText='height:192px;overflow-y:auto;display:flex;flex-direction:column;';
    list.style.overflowY='auto'; list.style.flex='none'; list.style.height='auto';
    list.parentElement.appendChild(sc); sc.appendChild(list);
  })()`);
  await frames(6);
  const measure = () => ev(`(() => {
    const l=document.querySelector('[data-exact-list-style="elliptical"]'),p=document.querySelector('#actual-port');
    return { lh:l.clientHeight,ls:l.scrollHeight,lt:l.scrollTop,ph:p.clientHeight,ps:p.scrollHeight,pt:p.scrollTop,
      q:+l.dataset.exactContourQsa,ri:+l.dataset.exactContourReindex,u:+l.dataset.exactContourUpdates };
  })()`);
  const a=await measure();
  expect(a.lh).toBe(a.ls);
  expect(a.ph).toBe(192);
  expect(a.ps).toBeLessThan(5000);
  for(let i=0;i<10;i++){
    await send('Input.dispatchMouseEvent',{type:'mouseWheel',x:96,y:96,deltaX:0,deltaY:80});
    await frames(3);
  }
  const b=await measure();
  expect(b.pt).toBeGreaterThan(600);
  expect(b.lt).toBe(0);
  expect(Math.abs(b.ps-a.ps)).toBeLessThan(1000);
  expect(b.q-a.q).toBe(0);
  expect(b.ri-a.ri).toBe(0);
  await frames(8);
  const c=await measure(); expect(c.u).toBe(b.u);
  await send('Emulation.setTouchEmulationEnabled',{enabled:true,maxTouchPoints:1});
  await send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x:96,y:145}]});
  for(let y of [130,110,90,70,50]){
    await send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{x:96,y}]}); await frames(2);
  }
  await send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});
  await frames(12);
  const d=await measure(); expect(d.pt).toBeGreaterThan(c.pt);
  await ev(`document.querySelector('#actual-port').focus()`);
  await send('Input.dispatchKeyEvent',{type:'keyDown',key:'End',code:'End',windowsVirtualKeyCode:35});
  await send('Input.dispatchKeyEvent',{type:'keyUp',key:'End',code:'End',windowsVirtualKeyCode:35});
  await frames(8);
  const end=await measure(); expect(Math.abs(end.ps-end.ph-end.pt)).toBeLessThanOrEqual(2);
  const last=await auditRow('round',192,192,'row-delete'); expect(last.fv&&last.pillOk&&last.hitOk).toBe(true);
  await ev(`(() => {
    const l=document.querySelector('[data-exact-list-style="elliptical"]'); l.style.height='192px';
    document.querySelector('#actual-port').scrollTop=0;
  })()`);
  await frames(8);
  const inner=await measure(); expect(inner.lh).toBe(192); expect(inner.ls).toBeGreaterThan(inner.lh);
  await send('Input.dispatchMouseEvent',{type:'mouseWheel',x:96,y:96,deltaX:0,deltaY:120});
  await frames(8);
  const moved=await measure(); expect(moved.lt).toBeGreaterThan(inner.lt); expect(moved.pt).toBe(0);
  await ev(`document.querySelector('[data-exact-list-style="elliptical"]').remove()`);
  await frames(6);
  expect(await ev('document.body.style.clipPath')).toBe('');
  expect(await ev('document.querySelector("#actual-port").dataset.exactContourScrollOwner')).toBeUndefined();
  expect(await ev('getComputedStyle(document.querySelector("#actual-port")).scrollbarWidth')).toBe('auto');
  await send('Emulation.setTouchEmulationEnabled',{enabled:false});
});

test('canonical compiled contourChrome emits shared core once and keeps chrome inside shape bounds', async () => {
  const combHtml = fixtures['/combined'];
  expect(combHtml.includes('data-exact-contour-chrome="bar"')).toBe(true);
  expect(combHtml.includes('data-exact-contour-chrome="action"')).toBe(true);
  expect(combHtml.includes('data-exact-list-style="elliptical"')).toBe(true);
  expect((combHtml.match(/function readSpec\(/g) || []).length).toBe(1);
  expect((combHtml.match(/const VALID=new Set/g) || []).length).toBe(1);
  const combScripts = [...combHtml.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]);
  const combContour = combScripts.filter((s) => s.includes('function readSpec('));
  expect(combContour.length).toBe(1);
  const combJs = combContour[0];
  expect(combJs.includes('/*dev*/')).toBe(false);
  expect(combJs.includes('st.stats')).toBe(false);
  expect(() => new Function(combJs)).not.toThrow();

  const chHtml = fixtures['/chrome-only'];
  expect(chHtml.includes('data-exact-contour-chrome="header"')).toBe(true);
  expect(chHtml.includes('data-exact-contour-chrome="search"')).toBe(true);
  expect(chHtml.includes('exactContourBound')).toBe(false);
  expect((chHtml.match(/function readSpec\(/g) || []).length).toBe(1);
  const chScripts = [...chHtml.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]);
  expect(chScripts.filter((s) => s.includes('function readSpec(')).length).toBe(1);

  const checkEl = (shape, w, h, tid, chin = 0, cornerR = 0) => ev(`(() => {
    const el = document.querySelector('[data-testid="${tid}"]');
    const r = el.getBoundingClientRect();
    const cx = ${w}/2, cy = ${h}/2, rad = Math.min(${w},${h})/2;
    let maxCorner = 0, ok = true;
    for (const [x,y] of [[r.left,r.top],[r.right,r.top],[r.left,r.bottom],[r.right,r.bottom]]) {
      if (${JSON.stringify(shape)} === 'round' || ${JSON.stringify(shape)} === 'flat-tire') {
        const d = Math.hypot(x-cx, y-cy); if (d > maxCorner) maxCorner = d;
        if (d > rad + 0.5) ok = false;
        if (${JSON.stringify(shape)} === 'flat-tire' && r.bottom > ${h - chin} + 0.5) ok = false;
      } else if (${JSON.stringify(shape)} === 'rounded-rect') {
        const cr = ${cornerR};
        const dx = x<cr?cr-x:x>${w}-cr?x-(${w}-cr):0, dy = y<cr?cr-y:y>${h}-cr?y-(${h}-cr):0;
        if (dx>0 && dy>0 && Math.hypot(dx,dy) > cr + 0.5) ok = false;
      }
    }
    const hit = document.elementFromPoint(r.left + r.width/2, Math.max(2, Math.min(${h}-2, r.top + r.height/2)));
    return { ok, hitOk: hit===el||el.contains(hit), w:+r.width.toFixed(1), h:+r.height.toFixed(1), t:+r.top.toFixed(1), b:+r.bottom.toFixed(1), maxCorner:+maxCorner.toFixed(2) };
  })()`);

  for (const [w, h, shape, chin, cornerR] of [
    [192, 192, 'round', 0, 0],
    [240, 240, 'flat-tire', 22, 0],
    [184, 224, 'rounded-rect', 0, 32],
  ]) {
    await open('/combined', { w, h, shape, chin, cornerR });
    const back = await checkEl(shape, w, h, 'back-btn', chin, cornerR);
    const search = await checkEl(shape, w, h, 'search-input', chin, cornerR);
    expect(back.ok && back.hitOk, `back ${shape} ${w}x${h}: ${JSON.stringify(back)}`).toBe(true);
    expect(search.ok && search.hitOk, `search ${shape} ${w}x${h}: ${JSON.stringify(search)}`).toBe(true);
    const scState = await ev(`(() => { const sc = document.querySelector('[data-exact-contour-scroll-owner]'); return { tagged: !!sc, sb: sc ? getComputedStyle(sc).scrollbarWidth : null }; })()`);
    expect(scState.tagged && scState.sb === 'none', `scroll owner ${shape} ${w}x${h}`).toBe(true);
    await ev(`(() => { const sc = document.querySelector('[data-exact-contour-scroll-owner]'); sc.scrollTop = sc.scrollHeight; })()`);
    await frames(5);
    const clear = await checkEl(shape, w, h, 'clear-filters', chin, cornerR);
    expect(clear.ok && clear.hitOk, `clear ${shape} ${w}x${h}: ${JSON.stringify(clear)}`).toBe(true);
  }

  // Dynamic resize 192 -> 240 flat-tire updates chrome and list without reload.
  await open('/combined', { w: 192, h: 192, shape: 'round' });
  await send('Emulation.setDeviceMetricsOverride', { width: 240, height: 240, deviceScaleFactor: 2, mobile: true });
  await ev(`(() => { const b=document.body; b.style.width='240px'; b.style.height='240px'; b.setAttribute('data-exact-display-shape','flat-tire'); b.style.setProperty('--exact-display-chin','22px'); })()`);
  await frames(6);
  const back240 = await checkEl('flat-tire', 240, 240, 'back-btn', 22, 0);
  const search240 = await checkEl('flat-tire', 240, 240, 'search-input', 22, 0);
  expect(back240.ok && back240.hitOk).toBe(true);
  expect(search240.ok && search240.hitOk).toBe(true);

  // Rect fallback clears chrome safety, active flag, and scroll-owner scrollbar hiding.
  await open('/combined', { w: 184, h: 224, shape: 'none' });
  const rectState = await ev(`(() => ({
    chromeSafe: document.querySelectorAll('[data-exact-chrome-safe]').length,
    active: document.querySelector('[data-exact-list-style="elliptical"]').dataset.exactContourActive || null,
    scrollOwner: document.querySelectorAll('[data-exact-contour-scroll-owner]').length,
    sb: getComputedStyle(document.querySelector('[data-exact-list-style="elliptical"]').parentElement).scrollbarWidth,
  }))()`);
  expect(rectState).toEqual({ chromeSafe: 0, active: null, scrollOwner: 0, sb: 'auto' });

  // Chrome-only Contract (no list/grouped) emits and protects header + search.
  await open('/chrome-only', { w: 192, h: 192, shape: 'round' });
  const hdr = await checkEl('round', 192, 192, 'hdr', 0, 0);
  const srch = await checkEl('round', 192, 192, 'filter-input', 0, 0);
  expect(hdr.ok && hdr.hitOk).toBe(true);
  expect(srch.ok && srch.hitOk).toBe(true);
  expect(exceptions).toEqual([]);
});

test('portable adaptive-elliptical and adaptive-* chrome fall back to ordinary inset-grouped and upgrade only on valid provenance', async () => {
  const html = fixtures['/adaptive'];
  expect(html.includes('data-exact-list-style="adaptive-elliptical"')).toBe(true);
  expect(html.includes('data-exact-contour-chrome="adaptive-bar"')).toBe(true);
  expect(html.includes('data-exact-contour-chrome="adaptive-action"')).toBe(true);
  const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]);
  const contour = scripts.filter((s) => s.includes('function readSpec('));
  expect(contour.length).toBe(1);
  expect(contour[0].length).toBeLessThanOrEqual(28500);
  expect((contour[0].match(/function readSpec\(/g) || []).length).toBe(1);
  expect((contour[0].match(/const VALID=new Set/g) || []).length).toBe(1);
  expect(() => new Function(contour[0])).not.toThrow();

  // Ordinary rect display: canonical inset-grouped card, no active contour, native scrollbar.
  await open('/adaptive', { w: 320, h: 480, shape: 'none' });
  const ord = await ev(`(() => {
    const l = document.querySelector('[data-exact-list-style="adaptive-elliptical"]');
    const card = l.querySelector('section > div');
    const ccs = getComputedStyle(card);
    return {
      active: l.dataset.exactContourActive || null,
      chromeSafe: document.querySelectorAll('[data-exact-chrome-safe]').length,
      scrollOwner: document.querySelectorAll('[data-exact-contour-scroll-owner]').length,
      cardOverflow: ccs.overflow,
      cardRadius: parseFloat(ccs.borderRadius) || 0,
      sb: getComputedStyle(l.parentElement).scrollbarWidth,
    };
  })()`);
  expect(ord.active).toBeNull();
  expect(ord.chromeSafe).toBe(0);
  expect(ord.scrollOwner).toBe(0);
  expect(ord.cardOverflow).toBe('hidden');
  expect(ord.cardRadius).toBeGreaterThan(0);
  expect(ord.sb).toBe('auto');

  // Explicit valid round provenance: upgrades to contour pills + protected chrome.
  const checkEl = (shape, w, h, tid, chin = 0, cornerR = 0) => ev(`(() => {
    const el = document.querySelector('[data-testid="${tid}"]');
    const r = el.getBoundingClientRect();
    const cx = ${w}/2, cy = ${h}/2, rad = Math.min(${w},${h})/2;
    let ok = true;
    for (const [x,y] of [[r.left,r.top],[r.right,r.top],[r.left,r.bottom],[r.right,r.bottom]]) {
      if (${JSON.stringify(shape)} === 'round' || ${JSON.stringify(shape)} === 'flat-tire') {
        if (Math.hypot(x-cx, y-cy) > rad + 0.5) ok = false;
        if (${JSON.stringify(shape)} === 'flat-tire' && r.bottom > ${h - chin} + 0.5) ok = false;
      } else if (${JSON.stringify(shape)} === 'rounded-rect') {
        const cr = ${cornerR};
        const dx = x<cr?cr-x:x>${w}-cr?x-(${w}-cr):0, dy = y<cr?cr-y:y>${h}-cr?y-(${h}-cr):0;
        if (dx>0 && dy>0 && Math.hypot(dx,dy) > cr + 0.5) ok = false;
      }
    }
    const hit = document.elementFromPoint(r.left + r.width/2, Math.max(2, Math.min(${h}-2, r.top + r.height/2)));
    return { ok, hitOk: hit===el||el.contains(hit) };
  })()`);

  for (const [w, h, shape, chin, cornerR] of [
    [192, 192, 'round', 0, 0],
    [240, 240, 'flat-tire', 22, 0],
    [184, 224, 'rounded-rect', 0, 32],
  ]) {
    await open('/adaptive', { w, h, shape, chin, cornerR });
    const up = await ev(`(() => {
      const l = document.querySelector('[data-exact-list-style="adaptive-elliptical"]');
      const card = l.querySelector('section > div');
      const sc = document.querySelector('[data-exact-contour-scroll-owner]');
      return {
        active: l.dataset.exactContourActive || null,
        cardBorder: getComputedStyle(card).borderTopStyle,
        cardOverflow: getComputedStyle(card).overflow,
        scTagged: !!sc,
        sb: sc ? getComputedStyle(sc).scrollbarWidth : null,
      };
    })()`);
    expect(up).toEqual({ active: shape, cardBorder: 'none', cardOverflow: 'visible', scTagged: true, sb: 'none' });
    const back = await checkEl(shape, w, h, 'back-btn', chin, cornerR);
    const search = await checkEl(shape, w, h, 'search-input', chin, cornerR);
    expect(back.ok && back.hitOk, `adaptive back ${shape}`).toBe(true);
    expect(search.ok && search.hitOk, `adaptive search ${shape}`).toBe(true);
    await ev(`(() => { const sc = document.querySelector('[data-exact-contour-scroll-owner]'); sc.scrollTop = sc.scrollHeight; })()`);
    await frames(5);
    const clear = await checkEl(shape, w, h, 'clear-filters', chin, cornerR);
    expect(clear.ok && clear.hitOk, `adaptive clear ${shape}`).toBe(true);
  }

  // Invalid provenance ("ua") restores ordinary inset-grouped card cleanly.
  await ev(`document.body.setAttribute('data-exact-display-shape-source','ua')`);
  await frames(5);
  const restored = await ev(`(() => {
    const l = document.querySelector('[data-exact-list-style="adaptive-elliptical"]');
    const card = l.querySelector('section > div');
    return {
      active: l.dataset.exactContourActive || null,
      chromeSafe: document.querySelectorAll('[data-exact-chrome-safe]').length,
      scrollOwner: document.querySelectorAll('[data-exact-contour-scroll-owner]').length,
      cardOverflow: getComputedStyle(card).overflow,
      cardRadius: parseFloat(getComputedStyle(card).borderRadius) || 0,
      sb: getComputedStyle(l.parentElement).scrollbarWidth,
    };
  })()`);
  expect(restored.active).toBeNull();
  expect(restored.chromeSafe).toBe(0);
  expect(restored.scrollOwner).toBe(0);
  expect(restored.cardOverflow).toBe('hidden');
  expect(restored.cardRadius).toBeGreaterThan(0);
  expect(restored.sb).toBe('auto');
  expect(exceptions).toEqual([]);
});

test('AGY029: owned-style rebase, asymmetric padding centering, focused input rim clearance, and small outer overflow owner', async () => {
  // 1. Flat-tire 240x240 chin=22: real Input.insertText('Linux') + same-size style overwrite rebase.
  await open('/agy029', { w: 240, h: 240, shape: 'flat-tire', chin: 22 });
  await ev(`document.querySelector('[data-testid="search-input"]').focus()`);
  await send('Input.insertText', { text: 'Linux' });
  await frames(4);
  // Same box size setAttribute('style', ...) overwrite matching Exact patch() (RO does not fire).
  await ev(`(() => {
    const bar = document.querySelector('[data-testid="search-bar"]');
    bar.setAttribute('style', 'width:154px;height:28px;margin-left:28px;margin-top:12px;flex-direction:row;align-items:center;gap:6px;display:flex;box-sizing:border-box;color:rgb(255, 0, 0);');
  })()`);
  await frames(4);
  const afterBar = await ev(`(() => {
    const bar = document.querySelector('[data-testid="search-bar"]');
    const bk = document.querySelector('[data-testid="back-btn"]');
    const br = bar.getBoundingClientRect(), kr = bk.getBoundingClientRect();
    const cx = kr.left + kr.width/2, cy = kr.top + kr.height/2;
    const hit = document.elementFromPoint(cx, cy);
    return {
      val: document.querySelector('[data-testid="search-input"]').value,
      color: getComputedStyle(bar).color,
      t: +br.top.toFixed(1),
      backDist: +Math.hypot(cx - 120, cy - 120).toFixed(2),
      hitOk: hit === bk || bk.contains(hit),
      safe: bar.dataset.exactChromeSafe,
    };
  })()`);
  expect(afterBar.val).toBe('Linux');
  expect(afterBar.color).toBe('rgb(255, 0, 0)');
  expect(afterBar.backDist).toBeLessThanOrEqual(120);
  expect(afterBar.hitOk).toBe(true);
  expect(afterBar.safe).toBe('1');
  expect(afterBar.t).toBeGreaterThanOrEqual(34);

  // Zero idle style mutation churn after rebase.
  const idleWrites = await ev(`(async () => {
    const bar = document.querySelector('[data-testid="search-bar"]');
    let c = 0;
    const mo = new MutationObserver(() => c++);
    mo.observe(bar, { attributes: true, attributeFilter: ['style'] });
    for (let i = 0; i < 6; i++) await new Promise(r => requestAnimationFrame(r));
    mo.disconnect();
    return c;
  })()`);
  expect(idleWrites).toBe(0);

  // Row style overwrite rebase + preserve latest authored color on elliptical list.
  const rowRebase = await ev(`(async () => {
    const row = document.querySelector('[data-testid="row-1"]');
    const prevW = row.style.width;
    row.setAttribute('style', 'min-height:44px;width:100%;padding-inline:14px;padding-block:8px;box-sizing:border-box;color:rgb(0, 128, 0);');
    await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    return { prevW, afterW: row.style.width, color: getComputedStyle(row).color };
  })()`);
  expect(rowRebase.afterW).toBe(rowRebase.prevW);
  expect(rowRebase.color).toBe('rgb(0, 128, 0)');

  // Rect fallback restores latest authored color and margin-top: 12px.
  await ev(`document.body.removeAttribute('data-exact-display-shape')`);
  await frames(4);
  const restBar = await ev(`(() => {
    const bar = document.querySelector('[data-testid="search-bar"]');
    return { safe: bar.dataset.exactChromeSafe || null, mt: bar.style.marginTop, color: getComputedStyle(bar).color };
  })()`);
  expect(restBar).toEqual({ safe: null, mt: '12px', color: 'rgb(255, 0, 0)' });

  // 2. Round 192x192 & 227x227: asymmetric padding centering + focused input rim clearance.
  for (const [w, h] of [[192, 192], [227, 227]]) {
    await open('/agy029', { w, h, shape: 'round' });
    await ev(`(() => {
      const inp = document.querySelector('[data-testid="search-input"]');
      inp.style.outline = '3px solid #007aff';
      inp.style.outlineOffset = '2px';
      inp.focus();
    })()`);
    await frames(5);
    const g = await ev(`(() => {
      const hdr = document.querySelector('[data-testid="padded-hdr"]').getBoundingClientRect();
      const act = document.querySelector('[data-testid="padded-action"]').getBoundingClientRect();
      const inp = document.querySelector('[data-testid="search-input"]').getBoundingClientRect();
      const cx = ${w}/2, cy = ${h}/2, rad = ${Math.min(w, h)}/2;
      let maxInp = 0;
      for (const [x, y] of [[inp.left - 5, inp.top - 5], [inp.right + 5, inp.top - 5], [inp.left - 5, inp.bottom + 5], [inp.right + 5, inp.bottom + 5]]) {
        maxInp = Math.max(maxInp, Math.hypot(x - cx, y - cy));
      }
      return {
        hdrCenter: +(hdr.left + hdr.width/2).toFixed(1),
        actCenter: +(act.left + act.width/2).toFixed(1),
        maxInpRim: +maxInp.toFixed(2),
        rad,
      };
    })()`);
    expect(Math.abs(g.hdrCenter - w / 2), `hdr center ${w}`).toBeLessThanOrEqual(1.5);
    expect(Math.abs(g.actCenter - w / 2), `act center ${w}`).toBeLessThanOrEqual(1.5);
    expect(g.maxInpRim, `focused input rim ${w}`).toBeLessThanOrEqual(g.rad + 1.0);
  }

  // 3. Inner non-overflowing (91/91) vs outer overflowing (204/192): outer must own scroll and hide sliver.
  await open('/agy029', { w: 192, h: 192, shape: 'round' });
  const scCheck = await ev(`(() => {
    const outer = document.querySelector('[data-testid="outer-sc"]');
    const l = document.querySelector('[data-testid="alist"]');
    return {
      innerH: l.clientHeight,
      innerSH: l.scrollHeight,
      innerOwner: l.dataset.exactContourScrollOwner || null,
      outerH: outer.clientHeight,
      outerSH: outer.scrollHeight,
      outerOwner: outer.dataset.exactContourScrollOwner || null,
      outerSB: getComputedStyle(outer).scrollbarWidth,
    };
  })()`);
  expect(scCheck.innerH).toBe(91);
  expect(scCheck.innerSH).toBeLessThanOrEqual(scCheck.innerH + 0.5);
  expect(scCheck.outerSH).toBeGreaterThan(scCheck.outerH);
  expect(scCheck.innerOwner).toBeNull();
  expect(scCheck.outerOwner).toBe('1');
  expect(scCheck.outerSB).toBe('none');
  expect(exceptions).toEqual([]);
});

test('AGY030: attribute toggle opt-in/off/reopt-in, role switch, same-turn authored rebase on invalidation, dynamic +4px overflow, multi-list toggle', async () => {
  // 1. Chrome opt-in -> remove attr -> reopt-in + role switch on SAME node.
  await open('/agy029', { w: 192, h: 192, shape: 'round' });
  const chLife = await ev(`(async () => {
    const w = () => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    const bar = document.querySelector('[data-testid="search-bar"]');
    const wasSafe = bar.dataset.exactChromeSafe;
    // Remove marker: must detach and leave authored styles alone.
    bar.removeAttribute('data-exact-contour-chrome');
    await w();
    const offSafe = bar.dataset.exactChromeSafe || null;
    bar.style.width = '111px';
    await w();
    const offKeptW = bar.style.width;
    // Re-add marker with same node: must re-attach and protect bar again.
    bar.setAttribute('data-exact-contour-chrome', 'adaptive-bar');
    await w();
    const reSafe = bar.dataset.exactChromeSafe || null;
    const reW = bar.getBoundingClientRect().width;
    // Role switch header -> action clears header justifyContent.
    const hdr = document.querySelector('[data-testid="padded-hdr"]');
    const hdrJust = hdr.style.justifyContent;
    hdr.setAttribute('data-exact-contour-chrome', 'adaptive-action');
    await w();
    const actJust = hdr.style.justifyContent;
    return { wasSafe, offSafe, offKeptW, reSafe, reW: Math.round(reW), hdrJust, actJust };
  })()`);
  expect(chLife.wasSafe).toBe('1');
  expect(chLife.offSafe).toBeNull();
  expect(chLife.offKeptW).toBe('111px');
  expect(chLife.reSafe).toBe('1');
  expect(chLife.reW).toBeLessThan(192);
  expect(chLife.hdrJust).toBe('center');
  expect(chLife.actJust).toBe('');

  // 2. List attribute toggle opt-in -> inset-grouped -> reopt-in on SAME node.
  const listLife = await ev(`(async () => {
    const w = () => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    const l = document.querySelector('[data-testid="alist"]');
    l.setAttribute('data-exact-list-style', 'inset-grouped');
    await w();
    const off = {
      bound: l.dataset.exactContourBound || null,
      active: l.dataset.exactContourActive || null,
      source: l.dataset.exactContourSource || null,
      clip: document.body.style.clipPath,
      cardOverflow: getComputedStyle(l.querySelector('section > div')).overflow,
    };
    l.setAttribute('data-exact-list-style', 'adaptive-elliptical');
    await w();
    const on = {
      bound: l.dataset.exactContourBound || null,
      active: l.dataset.exactContourActive || null,
      clip: document.body.style.clipPath.startsWith('circle('),
    };
    return { off, on };
  })()`);
  expect(listLife.off).toEqual({ bound: null, active: null, source: null, clip: '', cardOverflow: 'hidden' });
  expect(listLife.on).toEqual({ bound: '1', active: 'round', clip: true });

  // 3. Same-turn authored updates right before mask invalidation must NOT be clobbered.
  await open('/agy029', { w: 192, h: 192, shape: 'round' });
  const sameTurn = await ev(`(async () => {
    const w = () => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    const bar = document.querySelector('[data-testid="search-bar"]');
    const row = document.querySelector('[data-testid="row-1"]');
    const sec = document.querySelector('[data-testid="alist"] > section');
    bar.style.width = '111px';
    row.style.width = '88%';
    sec.style.paddingTop = '7px';
    document.body.style.clipPath = 'inset(2px)';
    document.body.removeAttribute('data-exact-display-shape');
    await w();
    return {
      barW: bar.style.width,
      barSafe: bar.dataset.exactChromeSafe || null,
      rowW: row.style.width,
      secPT: sec.style.paddingTop,
      clip: document.body.style.clipPath,
      active: document.querySelector('[data-testid="alist"]').dataset.exactContourActive || null,
    };
  })()`);
  expect(sameTurn).toEqual({
    barW: '111px',
    barSafe: null,
    rowW: '88%',
    secPT: '7px',
    clip: 'inset(2px)',
    active: null,
  });

  // 4. Dynamic overflow transition from exact fit (192/192) to +4px (196/192) via sibling growth.
  await open('/agy029', { w: 192, h: 192, shape: 'round' });
  const dynOv = await ev(`(async () => {
    const w = () => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    const outer = document.querySelector('[data-testid="outer-sc"]');
    const l = document.querySelector('[data-testid="alist"]');
    // Make inner non-overflowing (height matches content) and hide header/action so outer fits exactly.
    l.style.height = 'auto';
    outer.querySelector('[data-testid="padded-hdr"]').style.display = 'none';
    outer.querySelector('[data-testid="padded-action"]').style.display = 'none';
    const sib = document.createElement('div');
    sib.style.cssText = 'height:0px;flex:none;';
    outer.appendChild(sib);
    await w();
    // Wait once more if inner->outer rebind trims bottom clearance pb from 19px to 0px.
    const used0 = Math.ceil(l.getBoundingClientRect().bottom - outer.getBoundingClientRect().top + outer.scrollTop);
    const baseFit = Math.max(0, outer.clientHeight - used0);
    sib.style.height = (baseFit + 24) + 'px';
    await w(); await w();
    // Measure exact fit after outer is already settled (pb === 0).
    const used = Math.ceil(l.getBoundingClientRect().bottom - outer.getBoundingClientRect().top + outer.scrollTop);
    const exactFit = Math.max(0, outer.clientHeight - used);
    sib.style.height = exactFit + 'px';
    await w(); await w();
    const beforeSH = outer.scrollHeight;
    // Grow existing sibling by +4px so outer goes from exact fit (192/192) to +4px (196/192).
    sib.style.height = (exactFit + 4) + 'px';
    await w(); await w();
    return {
      beforeSH,
      afterSH: outer.scrollHeight,
      outerCH: outer.clientHeight,
      innerH: l.clientHeight,
      innerSH: l.scrollHeight,
      outerOwner: outer.dataset.exactContourScrollOwner || null,
      outerSB: getComputedStyle(outer).scrollbarWidth,
      innerOwner: l.dataset.exactContourScrollOwner || null,
    };
  })()`);
  expect(dynOv.innerSH).toBeLessThanOrEqual(dynOv.innerH + 0.5);
  expect(dynOv.afterSH).toBeGreaterThan(dynOv.outerCH);
  expect(dynOv.outerOwner).toBe('1');
  expect(dynOv.outerSB).toBe('none');
  expect(dynOv.innerOwner).toBeNull();

  // 5. Multiple lists sharing one shape owner: toggling one off preserves clip until both are off.
  await open('/agy029', { w: 192, h: 192, shape: 'round' });
  const multiToggle = await ev(`(async () => {
    const w = () => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    const a = document.querySelector('[data-testid="alist"]');
    const b = a.cloneNode(true);
    b.dataset.testid = 'blist';
    delete b.dataset.exactContourBound;
    a.parentElement.appendChild(b);
    await w();
    const both = a.dataset.exactContourBound === '1' && b.dataset.exactContourBound === '1';
    a.setAttribute('data-exact-list-style', 'inset-grouped');
    await w();
    const afterOne = document.body.style.clipPath.startsWith('circle(');
    b.setAttribute('data-exact-list-style', 'inset-grouped');
    await w();
    const afterBoth = document.body.style.clipPath;
    return { both, afterOne, afterBoth };
  })()`);
  expect(multiToggle).toEqual({ both: true, afterOne: true, afterBoth: '' });

  // Idle zero writes check across bar + list.
  const idle = await ev(`(async () => {
    let c = 0;
    const bar = document.querySelector('[data-testid="search-bar"]');
    const a = document.querySelector('[data-testid="alist"]');
    const mo = new MutationObserver(() => c++);
    mo.observe(bar, { attributes: true, attributeFilter: ['style', 'data-exact-chrome-safe'] });
    mo.observe(a, { attributes: true, attributeFilter: ['style', 'data-exact-contour-active'] });
    for (let i = 0; i < 6; i++) await new Promise(r => requestAnimationFrame(r));
    mo.disconnect();
    return c;
  })()`);
  expect(idle).toBe(0);
  expect(exceptions).toEqual([]);
});

test('AGY031: intrinsic title chord sizing prevents clipping on round192, handles dynamic titles and long-title cap', async () => {
  const probe = (shape, w, h, chin = 0, cornerR = 0) => ev(`(() => {
    const bar = document.querySelector('[data-testid="title-bar"]');
    const t = document.querySelector('[data-testid="nav-title"]');
    const bk = document.querySelector('[data-testid="nav-back"]');
    const row1 = document.querySelector('[data-testid="g-row-1"]');
    const br = bar.getBoundingClientRect(), tr = t.getBoundingClientRect(), kr = bk.getBoundingClientRect(), rr = row1.getBoundingClientRect();
    const rg = document.createRange(); rg.selectNodeContents(t);
    const intrinsic = rg.getBoundingClientRect().width;
    const cx = ${w}/2, cy = ${h}/2, rad = Math.min(${w},${h})/2;
    let maxCorner = 0, ok = true;
    for (const [x,y] of [[br.left,br.top],[br.right,br.top],[br.left,br.bottom],[br.right,br.bottom]]) {
      if (${JSON.stringify(shape)} === 'round' || ${JSON.stringify(shape)} === 'flat-tire') {
        const d = Math.hypot(x-cx, y-cy); if (d > maxCorner) maxCorner = d;
        if (d > rad + 0.5) ok = false;
        if (${JSON.stringify(shape)} === 'flat-tire' && br.bottom > ${h - chin} + 0.5) ok = false;
      } else if (${JSON.stringify(shape)} === 'rounded-rect') {
        const cr = ${cornerR};
        const dx = x<cr?cr-x:x>${w}-cr?x-(${w}-cr):0, dy = y<cr?cr-y:y>${h}-cr?y-(${h}-cr):0;
        if (dx>0 && dy>0 && Math.hypot(dx,dy) > cr + 0.5) ok = false;
      }
    }
    const hit = document.elementFromPoint(kr.left + kr.width/2, kr.top + kr.height/2);
    return {
      ok,
      hitOk: hit === bk || bk.contains(hit),
      barTop: +br.top.toFixed(1),
      barW: +br.width.toFixed(1),
      barCenter: +(br.left + br.width/2).toFixed(1),
      row1Top: +rr.top.toFixed(1),
      titleW: +tr.width.toFixed(2),
      intrinsic: +intrinsic.toFixed(2),
      clipped: t.scrollWidth > t.clientWidth + 0.5,
      maxCorner: +maxCorner.toFixed(2),
      rad,
    };
  })()`);

  for (const [w, h, shape, chin, cornerR] of [
    [192, 192, 'round', 0, 0],
    [227, 227, 'round', 0, 0],
    [240, 240, 'flat-tire', 22, 0],
    [184, 224, 'rounded-rect', 0, 32],
  ]) {
    await open('/agy031', { w, h, shape, chin, cornerR });
    const g = await probe(shape, w, h, chin, cornerR);
    expect(g.ok && g.hitOk, `safe+hit ${shape} ${w}x${h}: ${JSON.stringify(g)}`).toBe(true);
    expect(g.clipped, `clipped ${shape} ${w}x${h}: ${JSON.stringify(g)}`).toBe(false);
    expect(Math.abs(g.barCenter - w / 2), `center ${shape} ${w}`).toBeLessThanOrEqual(1.0);
    if (w === 192) expect(g.barTop).toBeLessThanOrEqual(48);
  }

  // Dynamic title/locale change: OK -> Graphics -> Einstellungen -> OK with zero idle writes.
  await open('/agy031', { w: 192, h: 192, shape: 'round' });
  await ev(`document.querySelector('[data-testid="nav-title"]').textContent = 'OK'`);
  await frames(5);
  const okG = await probe('round', 192, 192);
  expect(okG.clipped).toBe(false);

  await ev(`document.querySelector('[data-testid="nav-title"]').textContent = 'Graphics'`);
  await frames(5);
  const grG = await probe('round', 192, 192);
  expect(grG.clipped).toBe(false);
  expect(grG.barW).toBeGreaterThanOrEqual(okG.barW);

  await ev(`document.querySelector('[data-testid="nav-title"]').textContent = 'Einstellungen'`);
  await frames(5);
  const deG = await probe('round', 192, 192);
  expect(deG.ok && deG.hitOk).toBe(true);
  expect(deG.barTop).toBeLessThanOrEqual(48);
  expect(deG.row1Top).toBeLessThanOrEqual(92);

  await ev(`document.querySelector('[data-testid="nav-title"]').textContent = 'OK'`);
  await frames(5);
  const backOk = await probe('round', 192, 192);
  expect(backOk.barW).toBe(okG.barW);
  expect(backOk.barTop).toBe(okG.barTop);

  // Very long unbreakable title stays inside compact top band (never equator y=80),
  // uses ellipsis only when unavoidable, keeps center and first row above equator.
  await ev(`document.querySelector('[data-testid="nav-title"]').textContent = 'VeryLongUnbreakableConfigurationTitle'`);
  await frames(5);
  const longG = await probe('round', 192, 192);
  expect(longG.ok && longG.hitOk).toBe(true);
  expect(longG.clipped).toBe(true);
  expect(Math.abs(longG.barCenter - 96)).toBeLessThanOrEqual(1.0);
  expect(longG.barTop).toBeLessThanOrEqual(48);
  expect(longG.row1Top).toBeLessThanOrEqual(92);

  // Reduced-motion preserves compact top-band geometry.
  await open('/agy031', { w: 192, h: 192, shape: 'round', reduced: true });
  await ev(`document.querySelector('[data-testid="nav-title"]').textContent = 'VeryLongUnbreakableConfigurationTitle'`);
  await frames(5);
  const rmG = await probe('round', 192, 192);
  expect(rmG.ok && rmG.hitOk && rmG.barTop <= 48).toBe(true);

  // Rect fallback leaves ordinary layout un-managed.
  await open('/agy031', { w: 184, h: 224, shape: 'none' });
  const rectSafe = await ev(`document.querySelector('[data-testid="title-bar"]').dataset.exactChromeSafe || null`);
  expect(rectSafe).toBeNull();
  expect(exceptions).toEqual([]);
});

test('AGY033: search with nested flex input wrapper does not chase expanded width', async () => {
  const probe = (shape, w, h, chin = 0, cornerR = 0) => ev(`(() => {
    const bar = document.querySelector('[data-testid="search-bar"]');
    const bk = document.querySelector('[data-testid="back-btn"]');
    const br = bar.getBoundingClientRect(), kr = bk.getBoundingClientRect();
    const cx = ${w}/2, cy = ${h}/2, rad = Math.min(${w},${h})/2;
    let ok = true;
    for (const [x,y] of [[br.left,br.top],[br.right,br.top],[br.left,br.bottom],[br.right,br.bottom]]) {
      if (${JSON.stringify(shape)} === 'round' || ${JSON.stringify(shape)} === 'flat-tire') {
        if (Math.hypot(x-cx, y-cy) > rad + 0.5) ok = false;
        if (${JSON.stringify(shape)} === 'flat-tire' && br.bottom > ${h - chin} + 0.5) ok = false;
      } else if (${JSON.stringify(shape)} === 'rounded-rect') {
        const cr = ${cornerR};
        const dx = x<cr?cr-x:x>${w}-cr?x-(${w}-cr):0, dy = y<cr?cr-y:y>${h}-cr?y-(${h}-cr):0;
        if (dx>0 && dy>0 && Math.hypot(dx,dy) > cr + 0.5) ok = false;
      }
    }
    const hit = document.elementFromPoint(kr.left + kr.width/2, kr.top + kr.height/2);
    return {
      ok,
      hitOk: hit === bk || bk.contains(hit),
      x: +br.left.toFixed(1),
      y: +br.top.toFixed(1),
      w: +br.width.toFixed(1),
      h: +br.height.toFixed(1),
      center: +(br.left + br.width/2).toFixed(1),
      val: document.querySelector('[data-testid="search-input"]').value,
    };
  })()`);

  // flat240 must stay at default chord top (y<=40, w<=160), not chase expanded wrapper to y=58 w=186.
  await open('/agy033', { w: 240, h: 240, shape: 'flat-tire', chin: 22 });
  const f0 = await probe('flat-tire', 240, 240, 22);
  expect(f0.ok && f0.hitOk, `flat240 init: ${JSON.stringify(f0)}`).toBe(true);
  expect(f0.y).toBeLessThanOrEqual(40);
  expect(f0.w).toBeLessThanOrEqual(160);
  expect(Math.abs(f0.center - 120)).toBeLessThanOrEqual(1.0);

  // Real typing + clearing on same node must not drift downward.
  await ev(`document.querySelector('[data-testid="search-input"]').focus()`);
  await send('Input.insertText', { text: 'Linux' });
  await frames(5);
  const fTyped = await probe('flat-tire', 240, 240, 22);
  expect(fTyped.ok && fTyped.hitOk && fTyped.val === 'Linux').toBe(true);
  expect(fTyped.y).toBe(f0.y);
  expect(fTyped.w).toBe(f0.w);

  await ev(`document.querySelector('[data-testid="back-btn"]').click()`);
  await frames(5);
  const fCleared = await probe('flat-tire', 240, 240, 22);
  expect(fCleared.y).toBe(f0.y);
  expect(fCleared.w).toBe(f0.w);

  // Verify round192, round227, rounded-rect 184x224, and rect fallback.
  for (const [w, h, shape, chin, cornerR, maxY] of [
    [192, 192, 'round', 0, 0, 36],
    [227, 227, 'round', 0, 0, 40],
    [184, 224, 'rounded-rect', 0, 32, 12],
  ]) {
    await open('/agy033', { w, h, shape, chin, cornerR });
    const g = await probe(shape, w, h, chin, cornerR);
    expect(g.ok && g.hitOk, `${shape} ${w}x${h}: ${JSON.stringify(g)}`).toBe(true);
    expect(g.y, `${shape} ${w}x${h} top`).toBeLessThanOrEqual(maxY);
    expect(Math.abs(g.center - w / 2)).toBeLessThanOrEqual(1.0);
  }

  // Same nested wrapper under adaptive-bar also must not chase expanded wrapper width.
  await open('/agy033', { w: 240, h: 240, shape: 'flat-tire', chin: 22 });
  await ev(`document.querySelector('[data-testid="search-bar"]').setAttribute('data-exact-contour-chrome','adaptive-bar')`);
  await frames(5);
  const asBar = await probe('flat-tire', 240, 240, 22);
  expect(asBar.ok && asBar.hitOk).toBe(true);
  expect(asBar.y).toBeLessThanOrEqual(40);
  expect(asBar.w).toBeLessThanOrEqual(160);

  await open('/agy033', { w: 184, h: 224, shape: 'none' });
  expect(await ev(`document.querySelector('[data-testid="search-bar"]').dataset.exactChromeSafe || null`)).toBeNull();
  expect(exceptions).toEqual([]);
});
