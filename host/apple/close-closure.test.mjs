import { test, expect } from 'bun:test';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { closeMacClosure, verifyMacClosure } from './close-closure.mjs';

test.skipIf(process.platform !== 'darwin')('closure rewrite drops an absolute install name', () => {
  const dir = mkdtempSync(join(tmpdir(), 'exact-closure-'));
  const root = join(dir, 'root');
  const app = join(dir, 'App.app', 'Contents', 'MacOS');
  mkdirSync(root, { recursive: true });
  mkdirSync(app, { recursive: true });
  const clang = (args) => {
    const result = spawnSync('clang', args, { encoding: 'utf8' });
    expect(result.status, result.stderr).toBe(0);
  };
  const source = join(dir, 'dep.c');
  const main = join(dir, 'main.c');
  writeFileSync(source, 'int dep(void){return 1;}\n');
  writeFileSync(main, 'int dep(void); int main(void){return dep()-1;}\n');
  const built = join(root, 'libdep.dylib');
  clang(['-dynamiclib', '-o', built, source, '-install_name', '/nix/store/missing/libdep.dylib']);
  clang([main, built, '-o', join(app, 'App')]);
  const before = verifyMacClosure(app);
  expect(before.some(line => line.includes('/nix/store/missing/libdep.dylib'))).toBe(true);
  closeMacClosure(app, { roots: [root], identity: '-' });
  expect(verifyMacClosure(app)).toEqual([]);
  rmSync(dir, { recursive: true, force: true });
});
