import { test, expect } from 'bun:test';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { closeMacClosure, enforceMacClosure, verifyMacClosure } from './close-closure.mjs';

const clang = (args) => {
  const result = spawnSync('clang', args, { encoding: 'utf8' });
  expect(result.status, result.stderr).toBe(0);
};

function scratch() {
  const dir = mkdtempSync(join(tmpdir(), 'exact-closure-'));
  writeFileSync(join(dir, 'dep.c'), 'int dep(void){return 1;}\n');
  writeFileSync(join(dir, 'main.c'), 'int main(void){return 0;}\n');
  writeFileSync(join(dir, 'use.c'), 'int dep(void); int main(void){return dep();}\n');
  return dir;
}

test.skipIf(process.platform !== 'darwin')('closure rewrite drops an absolute install name', () => {
  const dir = scratch();
  const root = join(dir, 'root');
  const app = join(dir, 'App.app', 'Contents', 'MacOS');
  mkdirSync(root, { recursive: true });
  mkdirSync(app, { recursive: true });
  const built = join(root, 'libdep.dylib');
  clang(['-dynamiclib', '-o', built, join(dir, 'dep.c'), '-install_name', '/nix/store/missing/libdep.dylib']);
  clang([join(dir, 'use.c'), built, '-o', join(app, 'App')]);
  expect(verifyMacClosure(app, { requireSignature: false }).some(line => line.includes('/nix/store/missing/libdep.dylib'))).toBe(true);
  closeMacClosure(app, { roots: [root], identity: '-' });
  expect(verifyMacClosure(app)).toEqual([]);
  rmSync(dir, { recursive: true, force: true });
});

test.skipIf(process.platform !== 'darwin')('rejects an incompatible architecture instead of skipping it', () => {
  const dir = scratch();
  const app = join(dir, 'MacOS');
  mkdirSync(app, { recursive: true });
  clang(['-arch', 'x86_64', '-dynamiclib', '-o', join(app, 'libx86.dylib'), join(dir, 'dep.c')]);
  clang(['-arch', 'arm64', '-o', join(app, 'App'), join(dir, 'main.c')]);
  const errors = verifyMacClosure(app, { requireSignature: false });
  expect(errors.some(line => line.includes('libx86.dylib') && line.includes('x86_64'))).toBe(true);
  rmSync(dir, { recursive: true, force: true });
});

test.skipIf(process.platform !== 'darwin')('rejects two libraries that share an install name', () => {
  const dir = scratch();
  const app = join(dir, 'MacOS');
  const a = join(dir, 'root-a');
  const b = join(dir, 'root-b');
  mkdirSync(app, { recursive: true });
  mkdirSync(a, { recursive: true });
  mkdirSync(b, { recursive: true });
  const name = '/nix/store/same/libdep.dylib';
  clang(['-dynamiclib', '-o', join(a, 'libdep.dylib'), join(dir, 'dep.c'), '-install_name', name]);
  clang(['-dynamiclib', '-o', join(b, 'libdep.dylib'), join(dir, 'dep.c'), '-install_name', name]);
  clang([join(dir, 'use.c'), join(a, 'libdep.dylib'), '-o', join(app, 'App')]);
  expect(() => closeMacClosure(app, { roots: [a, b], identity: '-' })).toThrow(/ambiguous/);
  rmSync(dir, { recursive: true, force: true });
});

test.skipIf(process.platform !== 'darwin')('does not treat a different install name with the same filename as a match', () => {
  const dir = scratch();
  const app = join(dir, 'MacOS');
  const wrong = join(dir, 'wrong');
  const right = join(dir, 'right');
  mkdirSync(app, { recursive: true });
  mkdirSync(wrong, { recursive: true });
  mkdirSync(right, { recursive: true });
  clang(['-dynamiclib', '-o', join(wrong, 'libdep.dylib'), join(dir, 'dep.c'), '-install_name', '/nix/store/wrong/libdep.dylib']);
  clang(['-dynamiclib', '-o', join(right, 'libdep.dylib'), join(dir, 'dep.c'), '-install_name', '/nix/store/right/libdep.dylib']);
  clang([join(dir, 'use.c'), join(right, 'libdep.dylib'), '-o', join(app, 'App')]);
  closeMacClosure(app, { roots: [wrong, right], identity: '-' });
  const linked = spawnSync('otool', ['-L', join(app, 'App')], { encoding: 'utf8' });
  expect(linked.stdout).toContain('@loader_path/libdep.dylib');
  expect(linked.stdout).not.toContain('/nix/store/wrong/');
  rmSync(dir, { recursive: true, force: true });
});

test.skipIf(process.platform !== 'darwin')('an executable that links a library is not that library', () => {
  const dir = scratch();
  const app = join(dir, 'MacOS');
  const root = join(dir, 'root');
  mkdirSync(app, { recursive: true });
  mkdirSync(root, { recursive: true });
  const name = '/nix/store/only/libdep.dylib';
  clang(['-dynamiclib', '-o', join(root, 'libdep.dylib'), join(dir, 'dep.c'), '-install_name', name]);
  clang([join(dir, 'use.c'), join(root, 'libdep.dylib'), '-o', join(root, 'depcli')]);
  clang([join(dir, 'use.c'), join(root, 'libdep.dylib'), '-o', join(app, 'App')]);
  closeMacClosure(app, { roots: [root], identity: '-' });
  const linked = spawnSync('otool', ['-L', join(app, 'App')], { encoding: 'utf8' });
  expect(linked.stdout).toContain('@loader_path/libdep.dylib');
  rmSync(dir, { recursive: true, force: true });
});

test.skipIf(process.platform !== 'darwin')('rejects a loader path that escapes even when the basename exists locally', () => {
  const dir = scratch();
  const app = join(dir, 'App.app', 'Contents', 'MacOS');
  mkdirSync(app, { recursive: true });
  const built = join(dir, 'libdep.dylib');
  clang(['-dynamiclib', '-o', built, join(dir, 'dep.c'), '-install_name', '@loader_path/../../libdep.dylib']);
  clang([join(dir, 'use.c'), built, '-o', join(app, 'App')]);
  clang(['-dynamiclib', '-o', join(app, 'libdep.dylib'), join(dir, 'dep.c'), '-install_name', '@loader_path/libdep.dylib']);
  const errors = verifyMacClosure(app, { requireSignature: false });
  expect(errors.some(line => line.includes('escapes'))).toBe(true);
  rmSync(dir, { recursive: true, force: true });
});

test.skipIf(process.platform !== 'darwin')('a file beside the executable does not satisfy an rpath that does not search there', () => {
  const dir = scratch();
  const app = join(dir, 'App.app', 'Contents', 'MacOS');
  mkdirSync(join(dir, 'App.app', 'Contents', 'Frameworks'), { recursive: true });
  mkdirSync(app, { recursive: true });
  const built = join(dir, 'librp.dylib');
  clang(['-dynamiclib', '-o', built, join(dir, 'dep.c'), '-install_name', '@rpath/librp.dylib']);
  clang([join(dir, 'use.c'), built, '-o', join(app, 'App'), '-Wl,-rpath,@executable_path/../Frameworks']);
  clang(['-dynamiclib', '-o', join(app, 'librp.dylib'), join(dir, 'dep.c'), '-install_name', '@rpath/librp.dylib']);
  const errors = verifyMacClosure(app, { requireSignature: false });
  expect(errors.some(line => line.includes('librp.dylib') && line.includes('does not resolve'))).toBe(true);
  rmSync(dir, { recursive: true, force: true });
});

test.skipIf(process.platform !== 'darwin')('visits a nested framework with an absolute dependency', () => {
  const dir = scratch();
  const app = join(dir, 'App.app', 'Contents', 'MacOS');
  const fw = join(dir, 'App.app', 'Contents', 'Frameworks', 'Foo.framework');
  mkdirSync(app, { recursive: true });
  mkdirSync(fw, { recursive: true });
  clang(['-o', join(app, 'App'), join(dir, 'main.c')]);
  const ghost = join(dir, 'libghost.dylib');
  clang(['-dynamiclib', '-o', ghost, join(dir, 'dep.c'), '-install_name', '/tmp/not-in-bundle/libghost.dylib']);
  clang(['-dynamiclib', '-o', join(fw, 'Foo'), join(dir, 'dep.c'), ghost]);
  const errors = verifyMacClosure(app, { requireSignature: false });
  expect(errors.some(line => line.includes('/tmp/not-in-bundle/libghost.dylib'))).toBe(true);
  expect(() => enforceMacClosure(app, { requireSignature: false })).toThrow(/closure rejected/);
  rmSync(dir, { recursive: true, force: true });
});
