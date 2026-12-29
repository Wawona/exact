// Standalone Chromium CDP test for generic radiogroup keyboard ownership.
// Loads web/src/tab-recovery.js, web/src/tab-keys.js, and kernel/tables/schema.json
// directly without building or running the compiler binary.
import { describe, test, expect, beforeAll, afterAll } from 'bun:test';
import { readFileSync, existsSync, readdirSync, mkdtempSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { homedir, tmpdir } from 'node:os';

const repoRoot = resolve(import.meta.dir, '../..');
const schemaPath = join(repoRoot, 'kernel/tables/schema.json');
const recoverySrc = readFileSync(join(repoRoot, 'web/src/tab-recovery.js'), 'utf8');
const keysSrc = readFileSync(join(repoRoot, 'web/src/tab-keys.js'), 'utf8');
const schema = JSON.parse(readFileSync(schemaPath, 'utf8'));

function selectTemplate(src, part, selected) {
  const re = new RegExp(`/\\*${part}\\{\\*/([\\s\\S]*?)/\\*\\}else\\{\\*/([\\s\\S]*?)/\\*\\}${part}\\*/`, 'g');
  return src.replace(re, (_, yes, no) => (selected ? yes : no));
}

function buildRules({ overrideRadiogroupDirect } = {}) {
  const rules = { toolbar: { selector: '[tabindex]' } };
  for (const row of schema.roles) {
    let selector = row.memberTags.join(',');
    if (!selector) selector = row.memberRoles.map((r) => `[role=${r}]`).join(',');
    const direct =
      row.role === 'radiogroup' && overrideRadiogroupDirect !== undefined
        ? overrideRadiogroupDirect
        : row.scope !== 'descendants';
    rules[row.role] = {
      selector,
      direct,
      axis: row.axis,
      orient: row.orientation,
      press: row.press,
    };
  }
  return rules;
}

function buildRovingScript({ overrideRadiogroupDirect, recoveryOverride } = {}) {
  const rules = buildRules({ overrideRadiogroupDirect });
  let keys = keysSrc;
  keys = selectTemplate(keys, 'fragment', false);
  keys = selectTemplate(keys, 'guarded', true);
  keys = selectTemplate(keys, 'roving', true);
  const recovery = (recoveryOverride ?? recoverySrc).split('\n').map((l) => l.trim()).join('');
  const body = keys.split('\n').map((l) => l.trim()).join('');
  return `(()=>{const root=document,rules=${JSON.stringify(rules)};${recovery}${body}})();`;
}

function findChrome() {
  if (process.env.CHROME && existsSync(process.env.CHROME)) return process.env.CHROME;
  const cacheDirs = [
    join(homedir(), 'Library/Caches/ms-playwright'),
    join(homedir(), '.cache/ms-playwright'),
  ];
  for (const dir of cacheDirs) {
    if (!existsSync(dir)) continue;
    const entries = readdirSync(dir)
      .filter((n) => n.startsWith('chromium_headless_shell-') || n.startsWith('chromium-'))
      .sort()
      .reverse();
    for (const entry of entries) {
      const candidates = [
        join(dir, entry, 'chrome-headless-shell-mac-arm64/chrome-headless-shell'),
        join(dir, entry, 'chrome-headless-shell-mac-x64/chrome-headless-shell'),
        join(dir, entry, 'chrome-headless-shell-linux/chrome-headless-shell'),
        join(dir, entry, 'chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing'),
        join(dir, entry, 'chrome-mac-x64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing'),
        join(dir, entry, 'chrome-linux/chrome'),
      ];
      for (const c of candidates) {
        if (existsSync(c)) return c;
      }
    }
  }
  for (const bin of ['chromium', 'google-chrome', 'chromium-browser']) {
    const found = Bun.which(bin);
    if (found) return found;
  }
  throw new Error('No Chromium executable found (set CHROME=/path/to/chrome)');
}

const KEY_DEFS = {
  Tab: { key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 },
  Enter: { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' },
  ArrowUp: { key: 'ArrowUp', code: 'ArrowUp', windowsVirtualKeyCode: 38 },
  ArrowDown: { key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 },
  ArrowLeft: { key: 'ArrowLeft', code: 'ArrowLeft', windowsVirtualKeyCode: 37 },
  ArrowRight: { key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 },
  Home: { key: 'Home', code: 'Home', windowsVirtualKeyCode: 36 },
  End: { key: 'End', code: 'End', windowsVirtualKeyCode: 35 },
};

class CdpBrowser {
  constructor(proc, wsUrl, userDataDir) {
    this.proc = proc;
    this.wsUrl = wsUrl;
    this.userDataDir = userDataDir;
    this.ws = null;
    this.nextId = 1;
    this.pending = new Map();
    this.exceptions = [];
  }

  async connect() {
    this.ws = new WebSocket(this.wsUrl);
    await new Promise((res, rej) => {
      this.ws.addEventListener('open', res, { once: true });
      this.ws.addEventListener('error', rej, { once: true });
    });
    this.ws.addEventListener('message', (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.id && this.pending.has(msg.id)) {
        const { res, rej } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) rej(new Error(JSON.stringify(msg.error)));
        else res(msg.result);
      } else if (msg.method === 'Runtime.exceptionThrown') {
        this.exceptions.push(msg.params?.exceptionDetails?.text || 'exception');
      }
    });
  }

  send(method, params = {}, sessionId) {
    const id = this.nextId++;
    const payload = { id, method, params };
    if (sessionId) payload.sessionId = sessionId;
    return new Promise((res, rej) => {
      this.pending.set(id, { res, rej });
      this.ws.send(JSON.stringify(payload));
    });
  }

  async openHtml(html) {
    const { targetId } = await this.send('Target.createTarget', { url: 'about:blank' });
    const { sessionId } = await this.send('Target.attachToTarget', { targetId, flatten: true });
    this.exceptions = [];
    await this.send('Runtime.enable', {}, sessionId);
    await this.send('Page.enable', {}, sessionId);
    const loaded = new Promise((res) => {
      const onMsg = (ev) => {
        const msg = JSON.parse(ev.data);
        if (msg.sessionId === sessionId && msg.method === 'Page.loadEventFired') {
          this.ws.removeEventListener('message', onMsg);
          res();
        }
      };
      this.ws.addEventListener('message', onMsg);
    });
    const dataUrl = 'data:text/html;charset=utf-8,' + encodeURIComponent(html);
    await this.send('Page.navigate', { url: dataUrl }, sessionId);
    await loaded;
    await this.evalJs(sessionId, 'new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
    return {
      sessionId,
      targetId,
      eval: (expr) => this.evalJs(sessionId, expr),
      key: async (name) => {
        const k = KEY_DEFS[name];
        if (!k) throw new Error(`Unknown key: ${name}`);
        await this.send('Input.dispatchKeyEvent', { type: 'keyDown', ...k }, sessionId);
        await this.send('Input.dispatchKeyEvent', { type: 'keyUp', ...k, text: undefined }, sessionId);
        await this.evalJs(sessionId, 'new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      },
      exceptions: () => [...this.exceptions],
      close: async () => {
        await this.send('Target.closeTarget', { targetId });
      },
    };
  }

  async evalJs(sessionId, expression) {
    const res = await this.send(
      'Runtime.evaluate',
      { expression, returnByValue: true, awaitPromise: true },
      sessionId,
    );
    if (res.exceptionDetails) {
      throw new Error(`JS error: ${res.exceptionDetails.text} ${res.exceptionDetails.exception?.description || ''}`);
    }
    return res.result?.value;
  }

  async close() {
    try {
      this.ws?.close();
    } catch {}
    try {
      this.proc.kill();
    } catch {}
    try {
      rmSync(this.userDataDir, { recursive: true, force: true });
    } catch {}
  }
}

async function launchBrowser() {
  const exe = findChrome();
  const userDataDir = mkdtempSync(join(tmpdir(), 'exact-radiogroup-test-'));
  const proc = Bun.spawn(
    [
      exe,
      '--headless=new',
      '--no-sandbox',
      '--disable-gpu',
      '--disable-dev-shm-usage',
      '--remote-debugging-port=0',
      `--user-data-dir=${userDataDir}`,
      'about:blank',
    ],
    { stdout: 'ignore', stderr: 'pipe' },
  );
  const decoder = new TextDecoder();
  let buf = '';
  let wsUrl = null;
  const reader = proc.stderr.getReader();
  const deadline = Date.now() + 10000;
  while (Date.now() < deadline) {
    const { value, done } = await reader.read();
    if (done) break;
    buf += decoder.decode(value, { stream: true });
    const m = buf.match(/DevTools listening on (ws:\/\/[^\s]+)/);
    if (m) {
      wsUrl = m[1];
      break;
    }
  }
  reader.releaseLock();
  if (!wsUrl) {
    proc.kill();
    rmSync(userDataDir, { recursive: true, force: true });
    throw new Error(`Chrome failed to report DevTools URL: ${buf}`);
  }
  const browser = new CdpBrowser(proc, wsUrl, userDataDir);
  await browser.connect();
  return browser;
}

function pageHtml({ body, script }) {
  return `<!doctype html>
<html><head><meta charset="utf-8"><title>radiogroup keys</title>
<style>
  button { display: inline-block; padding: 6px 10px; min-width: 40px; min-height: 28px; }
  .card { padding: 4px; border: 1px solid #ccc; }
  .vh { visibility: hidden; }
</style></head><body>${body}
<script>
// Minimal radio click handler matching framework aria-checked updates.
document.addEventListener('click', e => {
  const b = e.target.closest('button[role="radio"]');
  if (!b || b.disabled || b.getAttribute('aria-disabled') === 'true') return;
  const g = b.closest('[role="radiogroup"]');
  if (!g) return;
  for (const r of g.querySelectorAll('button[role="radio"]')) {
    if (r.closest('[role="radiogroup"]') === g) {
      r.setAttribute('aria-checked', r === b ? 'true' : 'false');
    }
  }
  (self.__clicks ??= []).push(b.id);
});
</script>
<script>${script}</script>
</body></html>`;
}

const wrappedGroup = (id, items, attrs = '') => `
<div id="${id}" role="radiogroup" aria-label="${id}" ${attrs}>
  <section class="grouped-card">
    <div class="card">
      ${items.map((it) => `<div role="listitem" data-exact-item=""><button id="${it.id}" type="button" role="radio" aria-checked="${it.checked ? 'true' : 'false'}" ${it.attrs || ''}>${it.label || it.id}</button></div>`).join('')}
    </div>
  </section>
</div>`;

describe('generic radiogroup keyboard ownership (schema + tab-recovery + tab-keys)', () => {
  let browser;
  const fixedScript = buildRovingScript();
  const negativeScript = buildRovingScript({ overrideRadiogroupDirect: true });

  beforeAll(async () => {
    browser = await launchBrowser();
  });

  afterAll(async () => {
    await browser?.close();
  });

  test('schema.json declares radiogroup scope as descendants', () => {
    const radio = schema.roles.find((r) => r.role === 'radiogroup');
    expect(radio).toBeDefined();
    expect(radio.scope).toBe('descendants');
    expect(radio.press).toBe(true);
    expect(radio.axis).toBe('both');
    expect(radio.wraps).toBe(true);
    expect(radio.ends).toBe(false);
  });

  test('negative control: direct=true fails ArrowDown/ArrowUp on wrapped grouped-list cards', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: wrappedGroup('g', [
          { id: 'all', checked: true },
          { id: 'pinned' },
          { id: 'recent' },
        ]),
        script: negativeScript,
      }),
    );
    try {
      const initialStops = await page.eval(`[...document.querySelectorAll('button[role="radio"]')].map(b=>b.tabIndex)`);
      // With direct=true, members(p) returns [], so roving tabindex is never applied.
      expect(initialStops).toEqual([0, 0, 0]);

      await page.eval(`document.getElementById('all').focus(); self.__clicks=[];`);
      await page.key('ArrowDown');
      const afterDown = await page.eval(`({active:document.activeElement?.id,checked:document.querySelector('[aria-checked="true"]')?.id,clicks:self.__clicks})`);
      expect(afterDown.active).toBe('all');
      expect(afterDown.checked).toBe('all');
      expect(afterDown.clicks).toEqual([]);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('wrapped grouped-list cards: Tab, Enter, ArrowDown/Up wrapping, single roving tabindex', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: `<button id="before" type="button">before</button>` +
          wrappedGroup('scope', [
            { id: 'scope-all', checked: false },
            { id: 'scope-pinned', checked: true },
            { id: 'scope-recent', checked: false },
          ]) +
          `<button id="after" type="button">after</button>`,
        script: fixedScript,
      }),
    );
    try {
      const stops = await page.eval(`[...document.querySelectorAll('#scope button[role="radio"]')].map(b=>b.tabIndex)`);
      expect(stops).toEqual([-1, 0, -1]);

      await page.eval(`document.getElementById('before').focus(); self.__clicks=[];`);
      await page.key('Tab');
      expect(await page.eval(`document.activeElement?.id`)).toBe('scope-pinned');

      await page.key('Enter');
      expect(await page.eval(`({checked:document.querySelector('[aria-checked="true"]')?.id,clicks:self.__clicks})`)).toEqual({
        checked: 'scope-pinned',
        clicks: ['scope-pinned'],
      });

      await page.key('ArrowDown');
      expect(await page.eval(`({active:document.activeElement?.id,checked:document.querySelector('[aria-checked="true"]')?.id,stops:[...document.querySelectorAll('#scope button[role="radio"]')].map(b=>b.tabIndex)})`)).toEqual({
        active: 'scope-recent',
        checked: 'scope-recent',
        stops: [-1, -1, 0],
      });

      // Wraps from last to first.
      await page.key('ArrowDown');
      expect(await page.eval(`({active:document.activeElement?.id,checked:document.querySelector('[aria-checked="true"]')?.id,stops:[...document.querySelectorAll('#scope button[role="radio"]')].map(b=>b.tabIndex)})`)).toEqual({
        active: 'scope-all',
        checked: 'scope-all',
        stops: [0, -1, -1],
      });

      // ArrowUp wraps from first to last.
      await page.key('ArrowUp');
      expect(await page.eval(`({active:document.activeElement?.id,checked:document.querySelector('[aria-checked="true"]')?.id,stops:[...document.querySelectorAll('#scope button[role="radio"]')].map(b=>b.tabIndex)})`)).toEqual({
        active: 'scope-recent',
        checked: 'scope-recent',
        stops: [-1, -1, 0],
      });

      // Tab leaves group to next control, and Shift+Tab isn't needed to check stop persistence.
      await page.key('Tab');
      expect(await page.eval(`document.activeElement?.id`)).toBe('after');
      expect(await page.eval(`[...document.querySelectorAll('#scope button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([-1, -1, 0]);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('four sibling named radiogroups isolate stops and arrows', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body:
          `<button id="start" type="button">start</button>` +
          wrappedGroup('g1', [{ id: 'g1-a', checked: true }, { id: 'g1-b' }]) +
          wrappedGroup('g2', [{ id: 'g2-a' }, { id: 'g2-b', checked: true }]) +
          wrappedGroup('g3', [{ id: 'g3-a', checked: true }, { id: 'g3-b' }]) +
          wrappedGroup('g4', [{ id: 'g4-a' }, { id: 'g4-b', checked: true }]),
        script: fixedScript,
      }),
    );
    try {
      await page.eval(`document.getElementById('start').focus()`);
      const visited = [];
      for (let i = 0; i < 4; i++) {
        await page.key('Tab');
        visited.push(await page.eval(`document.activeElement?.id`));
      }
      expect(visited).toEqual(['g1-a', 'g2-b', 'g3-a', 'g4-b']);

      await page.key('ArrowDown');
      expect(await page.eval(`document.activeElement?.id`)).toBe('g4-a');
      expect(await page.eval(`document.getElementById('g1-a').getAttribute('aria-checked')`)).toBe('true');
      expect(await page.eval(`document.getElementById('g4-a').getAttribute('aria-checked')`)).toBe('true');
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('nested radiogroup, tablist, menu, and toolbar are not stolen by outer radiogroup', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: `
<div id="outer" role="radiogroup">
  <div class="card">
    <div role="listitem"><button id="o-a" type="button" role="radio" aria-checked="true">Outer A</button></div>
    <div id="inner" role="radiogroup">
      <div class="card">
        <div role="listitem"><button id="i-1" type="button" role="radio" aria-checked="true">Inner 1</button></div>
        <div role="listitem"><button id="i-2" type="button" role="radio">Inner 2</button></div>
      </div>
    </div>
    <div role="tablist"><button id="tab-r" type="button" role="radio">Tab radio</button></div>
    <div role="menu"><button id="menu-r" type="button" role="radio">Menu radio</button></div>
    <div role="toolbar"><button id="tb-r" type="button" role="radio">Toolbar radio</button></div>
    <div role="listitem"><button id="o-b" type="button" role="radio">Outer B</button></div>
  </div>
</div>`,
        script: fixedScript,
      }),
    );
    try {
      expect(await page.eval(`[document.getElementById('o-a').tabIndex, document.getElementById('o-b').tabIndex]`)).toEqual([0, -1]);
      expect(await page.eval(`[document.getElementById('i-1').tabIndex, document.getElementById('i-2').tabIndex]`)).toEqual([0, -1]);

      await page.eval(`document.getElementById('o-a').focus()`);
      await page.key('ArrowDown');
      expect(await page.eval(`document.activeElement?.id`)).toBe('o-b');
      await page.key('ArrowDown');
      expect(await page.eval(`document.activeElement?.id`)).toBe('o-a');

      await page.eval(`document.getElementById('i-2').focus()`);
      await page.key('ArrowDown');
      expect(await page.eval(`document.activeElement?.id`)).toBe('i-1');
      expect(await page.eval(`document.getElementById('o-a').getAttribute('aria-checked')`)).toBe('true');
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('skips disabled, aria-disabled, inert, hidden, and visibility:hidden members', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: `
<div id="g" role="radiogroup">
  <div class="card">
    <div role="listitem"><button id="a" type="button" role="radio">A</button></div>
    <div role="listitem"><button id="d1" type="button" role="radio" disabled>D1</button></div>
    <div role="listitem"><button id="d2" type="button" role="radio" aria-disabled="true" aria-checked="true">D2</button></div>
    <div role="listitem" inert><button id="d3" type="button" role="radio">D3</button></div>
    <div role="listitem" hidden><button id="d4" type="button" role="radio">D4</button></div>
    <div role="listitem" class="vh"><button id="d5" type="button" role="radio">D5</button></div>
    <div role="listitem"><button id="b" type="button" role="radio">B</button></div>
  </div>
</div>`,
        script: fixedScript,
      }),
    );
    try {
      // Checked aria-disabled D2 must not hold the roving Tab stop.
      expect(await page.eval(`document.getElementById('a').tabIndex`)).toBe(0);
      expect(await page.eval(`document.getElementById('d2').tabIndex`)).toBe(-1);

      await page.eval(`document.getElementById('a').focus()`);
      await page.key('ArrowDown');
      expect(await page.eval(`document.activeElement?.id`)).toBe('b');
      await page.key('ArrowUp');
      expect(await page.eval(`document.activeElement?.id`)).toBe('a');
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('empty and single-option radiogroups do not crash or spuriously press', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: wrappedGroup('empty', []) + wrappedGroup('single', [{ id: 'only', checked: true }]),
        script: fixedScript,
      }),
    );
    try {
      await page.eval(`document.getElementById('only').focus(); self.__clicks=[];`);
      await page.key('ArrowDown');
      await page.key('ArrowUp');
      expect(await page.eval(`({active:document.activeElement?.id,clicks:self.__clicks})`)).toEqual({
        active: 'only',
        clicks: [],
      });
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('RTL mirrors ArrowLeft/ArrowRight using group direction, not child direction', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: wrappedGroup(
          'rtl',
          [
            { id: 'r-a', checked: true, attrs: 'style="direction:ltr"' },
            { id: 'r-b', attrs: 'style="direction:ltr"' },
            { id: 'r-c', attrs: 'style="direction:ltr"' },
          ],
          'style="direction:rtl"',
        ),
        script: fixedScript,
      }),
    );
    try {
      await page.eval(`document.getElementById('r-a').focus()`);
      await page.key('ArrowLeft');
      expect(await page.eval(`document.activeElement?.id`)).toBe('r-b');
      await page.key('ArrowRight');
      expect(await page.eval(`document.activeElement?.id`)).toBe('r-a');
      await page.key('ArrowRight');
      expect(await page.eval(`document.activeElement?.id`)).toBe('r-c');
      await page.key('ArrowDown');
      expect(await page.eval(`document.activeElement?.id`)).toBe('r-a');
      await page.key('ArrowUp');
      expect(await page.eval(`document.activeElement?.id`)).toBe('r-c');
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('Home and End are not swallowed by radiogroup (ends=false)', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: wrappedGroup('g', [{ id: 'a' }, { id: 'b', checked: true }, { id: 'c' }]),
        script: fixedScript,
      }),
    );
    try {
      await page.eval(`
        self.__keys=[];
        document.getElementById('b').addEventListener('keydown', e => {
          self.__keys.push({key:e.key,defaultPrevented:e.defaultPrevented});
        });
        document.getElementById('b').focus();
      `);
      await page.key('Home');
      await page.key('End');
      expect(await page.eval(`document.activeElement?.id`)).toBe('b');
      expect(await page.eval(`self.__keys`)).toEqual([
        { key: 'Home', defaultPrevented: false },
        { key: 'End', defaultPrevented: false },
      ]);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('live DOM reorder and dynamic disable/hide recover focus and order', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: wrappedGroup('g', [
          { id: 'a', checked: true },
          { id: 'b' },
          { id: 'c' },
        ]),
        script: fixedScript,
      }),
    );
    try {
      // Reorder: move c before a. Order becomes [c, a, b].
      await page.eval(`
        const card = document.querySelector('#g .card');
        card.insertBefore(document.getElementById('c').parentNode, document.getElementById('a').parentNode);
        document.getElementById('b').focus();
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      await page.key('ArrowDown');
      expect(await page.eval(`document.activeElement?.id`)).toBe('c');

      // Disable currently focused radio stop: focus recovers to next eligible (a).
      await page.eval(`document.getElementById('c').disabled = true;`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`({active:document.activeElement?.id,stops:[document.getElementById('c').tabIndex,document.getElementById('a').tabIndex,document.getElementById('b').tabIndex]})`)).toEqual({
        active: 'a',
        stops: [-1, 0, -1],
      });

      // Hide wrapper ancestor of focused radio: focus recovers to next eligible (b).
      await page.eval(`document.getElementById('a').parentNode.hidden = true;`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`document.activeElement?.id`)).toBe('b');
      expect(await page.eval(`document.getElementById('b').tabIndex`)).toBe(0);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('route detach and reattach restores roving tabindex and arrow keys', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: `<main id="host">${wrappedGroup('g', [{ id: 'a' }, { id: 'b', checked: true }, { id: 'c' }])}</main>`,
        script: fixedScript,
      }),
    );
    try {
      await page.eval(`
        self.__detached = document.getElementById('g');
        self.__detached.remove();
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      await page.eval(`document.getElementById('host').appendChild(self.__detached);`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');

      expect(await page.eval(`[...document.querySelectorAll('#g button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([-1, 0, -1]);
      await page.eval(`document.getElementById('b').focus()`);
      await page.key('ArrowDown');
      expect(await page.eval(`document.activeElement?.id`)).toBe('c');
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('unrelated controls inside wrapper are not intercepted', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: `
<div id="g" role="radiogroup">
  <div class="card">
    <div role="listitem"><button id="a" type="button" role="radio" aria-checked="true">A</button></div>
    <div role="listitem"><input id="txt" type="text" value="hello"></div>
    <div role="listitem"><button id="plain" type="button">Plain</button></div>
    <div role="listitem"><button id="b" type="button" role="radio">B</button></div>
  </div>
</div>`,
        script: fixedScript,
      }),
    );
    try {
      await page.eval(`
        self.__ev=[];
        for (const id of ['txt', 'plain']) {
          document.getElementById(id).addEventListener('keydown', e => self.__ev.push({id, dp:e.defaultPrevented}));
        }
        document.getElementById('txt').focus();
      `);
      await page.key('ArrowDown');
      await page.eval(`document.getElementById('plain').focus()`);
      await page.key('ArrowDown');
      expect(await page.eval(`self.__ev`)).toEqual([
        { id: 'txt', dp: false },
        { id: 'plain', dp: false },
      ]);
      expect(await page.eval(`document.getElementById('plain').tabIndex`)).toBe(0);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('negative control: prior tab-recovery.js overwrites authored negative tabindex', async () => {
    const priorRecovery = Bun.spawnSync(['git', 'show', 'HEAD:web/src/tab-recovery.js'], { cwd: repoRoot }).stdout.toString();
    const priorScript = buildRovingScript({ recoveryOverride: priorRecovery });
    const page = await browser.openHtml(
      pageHtml({
        body: wrappedGroup('g', [
          { id: 'a' },
          { id: 'b', checked: true, attrs: 'tabindex="-1"' },
          { id: 'c' },
        ]),
        script: priorScript,
      }),
    );
    try {
      // Prior runtime ignored authored tabindex="-1" and promoted checked b to 0.
      const stops = await page.eval(`[...document.querySelectorAll('#g button[role="radio"]')].map(b=>b.tabIndex)`);
      expect(stops).toEqual([-1, 0, -1]);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('authored negative tabindex: checked/selected entry, focused suppression, focusout restore', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body:
          `<button id="outside" type="button">outside</button>` +
          wrappedGroup('rg', [
            { id: 'r-a' },
            { id: 'r-b', checked: true, attrs: 'tabindex="-1"' },
            { id: 'r-c' },
          ]) +
          `<div id="tl" role="tablist">
            <button id="t-a" type="button" role="tab">TA</button>
            <button id="t-b" type="button" role="tab" aria-selected="true" tabindex="-1">TB</button>
            <button id="t-c" type="button" role="tab">TC</button>
          </div>`,
        script: fixedScript,
      }),
    );
    try {
      // Checked/selected members with authored tabindex="-1" are excluded from Tab entry.
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([0, -1, -1]);
      expect(await page.eval(`[...document.querySelectorAll('#tl button[role="tab"]')].map(b=>b.tabIndex)`)).toEqual([0, -1, -1]);

      // Focused authored-negative member suppresses other stops (no Tab stop while focused).
      await page.eval(`document.getElementById('r-b').focus()`);
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([-1, -1, -1]);

      // Leaving focus restores the group's Tab entry stop.
      await page.eval(`document.getElementById('outside').focus()`);
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([0, -1, -1]);

      // Same for tablist.
      await page.eval(`document.getElementById('t-b').focus()`);
      expect(await page.eval(`[...document.querySelectorAll('#tl button[role="tab"]')].map(b=>b.tabIndex)`)).toEqual([-1, -1, -1]);
      await page.eval(`document.getElementById('outside').focus()`);
      expect(await page.eval(`[...document.querySelectorAll('#tl button[role="tab"]')].map(b=>b.tabIndex)`)).toEqual([0, -1, -1]);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('authored negative tabindex: all-negative group has no Tab stop yet keeps arrows and recovery', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: wrappedGroup('rg', [
          { id: 'a', checked: true, attrs: 'tabindex="-1"' },
          { id: 'b', attrs: 'tabindex="-1"' },
          { id: 'c', attrs: 'tabindex="-1"' },
        ]),
        script: fixedScript,
      }),
    );
    try {
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([-1, -1, -1]);

      // Arrows still traverse and press authored-negative members without promoting them to 0.
      await page.eval(`document.getElementById('a').focus(); self.__clicks=[];`);
      await page.key('ArrowRight');
      expect(await page.eval(`({active:document.activeElement?.id,clicks:self.__clicks,stops:[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)})`)).toEqual({
        active: 'b',
        clicks: ['b'],
        stops: [-1, -1, -1],
      });

      // Disabling focused authored-negative member still recovers focus without making any stop 0.
      await page.eval(`document.getElementById('b').disabled = true`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`({active:document.activeElement?.id,stops:[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)})`)).toEqual({
        active: 'c',
        stops: [-1, -1, -1],
      });
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('dynamic author tabindex=-1 (even matching runtime -1) and removal are distinguished', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: wrappedGroup('rg', [
          { id: 'a', checked: true },
          { id: 'b' },
          { id: 'c' },
        ]),
        script: fixedScript,
      }),
    );
    try {
      // Initially runtime wrote: a=0, b=-1, c=-1.
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([0, -1, -1]);

      // Author explicitly marks b (already runtime -1) via setAttribute AND c via .tabIndex property.
      await page.eval(`
        document.getElementById('b').setAttribute('tabindex', '-1');
        document.getElementById('c').tabIndex = -1;
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');

      // Author now also marks a as -1; neither b nor c may be promoted over the author's -1!
      await page.eval(`document.getElementById('a').setAttribute('tabindex', '-1')`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([-1, -1, -1]);

      // Author removes tabindex from b: b becomes eligible and becomes the sole stop.
      await page.eval(`document.getElementById('b').removeAttribute('tabindex')`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([-1, 0, -1]);

      // Route detach/reattach preserves authored negative status of a and c.
      await page.eval(`
        const g = document.getElementById('rg');
        g.remove();
        document.body.append(g);
        document.getElementById('b').setAttribute('tabindex', '-1');
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([-1, -1, -1]);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('toolbar keeps author-bound roving tabindex recovery when active button is removed', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: `
<div id="tb" role="toolbar">
  <button id="t0" type="button" tabindex="-1">Bold</button>
  <button id="t1" type="button" tabindex="-1">Italic</button>
  <button id="t2" type="button" tabindex="0">Code</button>
</div>`,
        script: fixedScript,
      }),
    );
    try {
      expect(await page.eval(`[...document.querySelectorAll('#tb button')].map(b=>b.tabIndex)`)).toEqual([-1, -1, 0]);
      await page.eval(`document.getElementById('t2').focus(); document.getElementById('t2').remove();`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      // Toolbar must still promote preceding button to 0 and focus it.
      expect(await page.eval(`({active:document.activeElement?.id,stops:[...document.querySelectorAll('#tb button')].map(b=>b.tabIndex)})`)).toEqual({
        active: 't1',
        stops: [-1, 0],
      });
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('actual tab-recovery.js behavior for menu enclosing radiogroup (documents oracle divergence)', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: `
<div id="menu" role="menu">
  <button id="m-a" type="button">A</button>
  <div id="radios" role="radiogroup">
    <button id="r-b" type="button" role="radio" aria-checked="true">B</button>
    <button id="r-c" type="button" role="radio">C</button>
  </div>
  <button id="m-d" type="button">D</button>
</div>`,
        script: fixedScript,
      }),
    );
    try {
      // Nearest composite ownership: menu skips nested radiogroup (goes m-a -> m-d, NOT r-b).
      // This differs from legacy exact2 oracle role-key-cases.json line 152.
      await page.eval(`document.getElementById('m-a').focus()`);
      await page.key('ArrowDown');
      expect(await page.eval(`document.activeElement?.id`)).toBe('m-d');

      // Radiogroup owns arrows on its own members and presses destination.
      await page.eval(`document.getElementById('r-b').focus(); self.__clicks=[];`);
      await page.key('ArrowDown');
      expect(await page.eval(`({active:document.activeElement?.id,clicks:self.__clicks})`)).toEqual({
        active: 'r-c',
        clicks: ['r-c'],
      });

      // Home/End on nested radio do not fall through to enclosing menu in tab-keys.js.
      await page.eval(`self.__keys=[]; document.getElementById('r-b').addEventListener('keydown', e => self.__keys.push({k:e.key,dp:e.defaultPrevented})); document.getElementById('r-b').focus();`);
      await page.key('Home');
      await page.key('End');
      expect(await page.eval(`document.activeElement?.id`)).toBe('r-b');
      expect(await page.eval(`self.__keys`)).toEqual([
        { k: 'Home', dp: false },
        { k: 'End', dp: false },
      ]);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('detach/reattach re-syncs unobserved author tabindex changes while keeping unchanged runtime -1', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: wrappedGroup('rg', [
          { id: 'a', checked: true },
          { id: 'b' },
          { id: 'c' },
        ]),
        script: fixedScript,
      }),
    );
    try {
      // Initially: a=0 (checked), b=-1 (runtime), c=-1 (runtime).
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([0, -1, -1]);

      // Detach and reattach with NO author change: runtime -1 on b and c must NOT turn into authored neg.
      await page.eval(`
        const rg = document.getElementById('rg');
        rg.remove();
        document.body.append(rg);
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      await page.eval(`document.getElementById('a').setAttribute('tabindex', '-1')`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([-1, 0, -1]);

      // Reset a to eligible, then detach and mutate a (to -1) and b (removed) while unobserved.
      await page.eval(`(() => {
        const rg = document.getElementById('rg');
        const a = rg.querySelector('#a');
        const b = rg.querySelector('#b');
        const c = rg.querySelector('#c');
        rg.remove();
        a.setAttribute('tabindex', '-1');
        b.removeAttribute('tabindex');
        c.setAttribute('tabindex', '-1');
        document.body.append(rg);
      })()`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([-1, 0, -1]);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('transfer between toolbar and radiogroup respects authored vs runtime tabindex', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: `
<div id="tb" role="toolbar">
  <button id="tb-auth" type="button" tabindex="-1">Auth</button>
  <button id="tb-active" type="button" tabindex="0">Active</button>
</div>
<div id="rg" role="radiogroup">
  <button id="r-a" type="button" role="radio" tabindex="-1">RA</button>
  <button id="r-b" type="button" role="radio" aria-checked="true">RB</button>
</div>`,
        script: fixedScript,
      }),
    );
    try {
      // Move toolbar's authored -1 button into radiogroup as radio and disable r-b:
      // tb-auth must remain excluded (authored -1), so stop becomes null (not tb-auth).
      await page.eval(`
        const auth = document.getElementById('tb-auth');
        auth.setAttribute('role', 'radio');
        document.getElementById('rg').append(auth);
        document.getElementById('r-b').disabled = true;
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`[document.getElementById('r-a').tabIndex, document.getElementById('tb-auth').tabIndex]`)).toEqual([-1, -1]);

      // Move toolbar button whose runtime tabindex was set to -1 into radiogroup: stays eligible.
      await page.eval(`
        const act = document.getElementById('tb-active');
        const tb2 = document.createElement('button');
        tb2.id = 'tb-new'; tb2.tabIndex = 0;
        document.getElementById('tb').append(tb2);
        tb2.focus();
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      await page.eval(`
        const moved = document.getElementById('tb-active');
        moved.setAttribute('role', 'radio');
        document.getElementById('rg').append(moved);
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`document.getElementById('tb-active').tabIndex`)).toBe(0);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('pending drain does not re-read runtime -1 as authored negative after author sets 0', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: wrappedGroup('rg', [
          { id: 'a', attrs: 'tabindex="-1"' },
          { id: 'b', checked: true },
        ]),
        script: fixedScript,
      }),
    );
    try {
      await page.eval(`
        const a = document.getElementById('a');
        const b = document.getElementById('b');
        a.setAttribute('tabindex', '0');
        b.focus();
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      // Now author marks b as -1 while b is focused: no Tab stop while b holds focus.
      await page.eval(`document.getElementById('b').setAttribute('tabindex', '-1')`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`({a:document.getElementById('a').tabIndex,b:document.getElementById('b').tabIndex})`)).toEqual({
        a: -1,
        b: -1,
      });
      // Once focus leaves b, a MUST become the sole Tab stop (proving pending drain did not mark a as neg).
      await page.eval(`document.getElementById('b').blur()`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`({a:document.getElementById('a').tabIndex,b:document.getElementById('b').tabIndex})`)).toEqual({
        a: 0,
        b: -1,
      });
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('external aria-checked and aria-selected updates move Tab stop when focus is outside', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body:
          `<button id="out" type="button">out</button>` +
          wrappedGroup('rg', [
            { id: 'r-a', checked: true },
            { id: 'r-b' },
            { id: 'r-c' },
          ]) +
          `<div id="tl" role="tablist">
            <button id="t-a" type="button" role="tab" aria-selected="true">TA</button>
            <button id="t-b" type="button" role="tab">TB</button>
            <button id="t-c" type="button" role="tab">TC</button>
          </div>`,
        script: fixedScript,
      }),
    );
    try {
      await page.eval(`document.getElementById('out').focus()`);
      // External selection change while focus is outside moves Tab entry stop to r-c and t-c.
      await page.eval(`
        document.getElementById('r-a').setAttribute('aria-checked', 'false');
        document.getElementById('r-c').setAttribute('aria-checked', 'true');
        document.getElementById('t-a').setAttribute('aria-selected', 'false');
        document.getElementById('t-c').setAttribute('aria-selected', 'true');
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([-1, -1, 0]);
      expect(await page.eval(`[...document.querySelectorAll('#tl button[role="tab"]')].map(b=>b.tabIndex)`)).toEqual([-1, -1, 0]);

      // When focus IS inside the group, external aria-checked change does NOT steal the focused stop.
      await page.eval(`document.getElementById('r-b').focus()`);
      await page.eval(`
        document.getElementById('r-c').setAttribute('aria-checked', 'false');
        document.getElementById('r-a').setAttribute('aria-checked', 'true');
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`({active:document.activeElement?.id,stops:[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)})`)).toEqual({
        active: 'r-b',
        stops: [-1, 0, -1],
      });
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('massive 150k MutationObserver batch does not overflow call stack', async () => {
    const page = await browser.openHtml(
      pageHtml({
        body: wrappedGroup('rg', [{ id: 'a', checked: true }, { id: 'b' }]) + `<div id="m"></div>`,
        script: fixedScript,
      }),
    );
    try {
      await page.eval(`
        const m = document.getElementById('m');
        for (let i = 0; i < 150000; i++) m.append(document.createElement('i'));
        document.getElementById('b').focus();
      `);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      expect(await page.eval(`[...document.querySelectorAll('#rg button[role="radio"]')].map(b=>b.tabIndex)`)).toEqual([-1, 0]);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });

  test('1000-member radiogroup bounds MutationObserver takeRecords calls to O(1) per update', async () => {
    const items = Array.from({ length: 1000 }, (_, i) => `<button id="m${i}" type="button" role="radio"${i === 0 ? ' aria-checked="true"' : ''}>${i}</button>`).join('');
    const page = await browser.openHtml(
      `<!doctype html><body><div id="rg" role="radiogroup">${items}</div>
      <script>
        self.__takeCalls = 0;
        const origTake = MutationObserver.prototype.takeRecords;
        MutationObserver.prototype.takeRecords = function() {
          self.__takeCalls++;
          return origTake.call(this);
        };
      </script>
      <script>${fixedScript}</script></body>`,
    );
    try {
      const initial = await page.eval(`({takes:self.__takeCalls,zero:document.getElementById('m0').tabIndex,last:document.getElementById('m999').tabIndex})`);
      expect(initial.zero).toBe(0);
      expect(initial.last).toBe(-1);
      // 1 capture() + 1 post-loop takeRecords() = 2 total (NOT 2000!).
      expect(initial.takes).toBeLessThanOrEqual(4);

      await page.eval(`self.__takeCalls = 0; document.getElementById('m500').focus();`);
      await page.eval('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
      const after = await page.eval(`({takes:self.__takeCalls,zero:document.getElementById('m0').tabIndex,mid:document.getElementById('m500').tabIndex})`);
      expect(after.zero).toBe(-1);
      expect(after.mid).toBe(0);
      expect(after.takes).toBeLessThanOrEqual(4);
      expect(page.exceptions()).toEqual([]);
    } finally {
      await page.close();
    }
  });
});
