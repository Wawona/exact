// Bundle-relative Mach-O closure for macOS apps.
// Collects non-system dylibs, copies them beside the executable, and rewrites
// install names to @loader_path. System libraries stay where Apple ships them.
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, readdirSync, statSync } from 'node:fs';
import { basename, delimiter, join } from 'node:path';

const SYSTEM = ['/usr/lib/', '/System/'];

function run(cmd, args) {
  const result = spawnSync(cmd, args, { encoding: 'utf8' });
  if (result.status !== 0) {
    throw new Error(`${cmd} ${args.join(' ')} failed: ${(result.stderr || result.stdout || '').trim()}`);
  }
  return result.stdout || '';
}

export function isSystemLibrary(path) {
  return SYSTEM.some(prefix => path.startsWith(prefix));
}

export function loadCommands(file) {
  const lines = run('otool', ['-L', file]).split('\n').slice(1);
  return lines.map(line => line.trim().split(' (')[0]).filter(Boolean);
}

/** A dylib's first `otool -L` row is its install name. An executable has none. */
export function dependencies(file) {
  const loads = loadCommands(file);
  if (loads.length && basename(loads[0]) === basename(file)) return loads.slice(1);
  return loads;
}

function rpaths(file) {
  const text = run('otool', ['-l', file]);
  const found = [];
  for (const line of text.split('\n')) {
    const match = line.match(/^\s+path (.+) \(offset /);
    if (match) found.push(match[1]);
  }
  return found;
}

function architecture(file) {
  const text = run('otool', ['-hv', file]);
  const arm = text.includes(' ARM64') || text.includes('\tARM64');
  return arm ? 'arm64' : 'other';
}

function findFile(dep, roots) {
  if (existsSync(dep)) return dep;
  const name = basename(dep);
  const visit = (dir, depth) => {
    if (depth < 0 || !existsSync(dir)) return null;
    let entries = [];
    try { entries = readdirSync(dir); } catch { return null; }
    for (const entry of entries) {
      const path = join(dir, entry);
      let info;
      try { info = statSync(path); } catch { continue; }
      if (info.isFile() && entry === name) return path;
      if (info.isDirectory()) {
        const hit = visit(path, depth - 1);
        if (hit) return hit;
      }
    }
    return null;
  };
  for (const root of roots) {
    const hit = visit(root, 4);
    if (hit) return hit;
  }
  return null;
}

function machos(directory) {
  return readdirSync(directory).map(name => join(directory, name)).filter(path => {
    try { return statSync(path).isFile() && architecture(path) !== 'other'; } catch { return false; }
  });
}

/** Rewrite one executable directory. Returns basenames copied in. */
export function closeMacClosure(directory, { roots = [], identity = '-' } = {}) {
  const added = [];
  const seen = new Set();
  const queue = machos(directory);
  const copied = new Map();
  while (queue.length) {
    const file = queue.pop();
    if (seen.has(file)) continue;
    seen.add(file);
    for (const dep of dependencies(file)) {
      if (!dep.startsWith('/') || isSystemLibrary(dep)) continue;
      const name = basename(dep);
      if (copied.has(name) && copied.get(name) !== dep && !existsSync(dep)) continue;
      const source = findFile(dep, roots);
      if (!source) throw new Error(`unresolved non-system library ${dep} required by ${file}`);
      const dest = join(directory, name);
      if (!existsSync(dest)) {
        copyFileSync(source, dest);
        added.push(name);
        queue.push(dest);
      } else if (!seen.has(dest)) queue.push(dest);
      copied.set(name, source);
    }
  }
  const files = machos(directory).sort((a, b) => Number(a.endsWith('.dylib')) - Number(b.endsWith('.dylib'))).reverse();
  for (const file of files) {
    for (const dep of dependencies(file)) {
      if (!dep.startsWith('/') || isSystemLibrary(dep)) continue;
      const name = basename(dep);
      if (!existsSync(join(directory, name))) throw new Error(`missing bundled ${name} for ${dep}`);
      run('install_name_tool', ['-change', dep, `@loader_path/${name}`, file]);
    }
    for (const path of rpaths(file)) {
      if (path.startsWith('/')) run('install_name_tool', ['-delete_rpath', path, file]);
    }
    if (!rpaths(file).includes('@loader_path')) run('install_name_tool', ['-add_rpath', '@loader_path', file]);
    const id = loadCommands(file)[0];
    const name = basename(file);
    if (name.endsWith('.dylib') && id && !id.startsWith('@')) {
      run('install_name_tool', ['-id', `@loader_path/${name}`, file]);
    }
    run('codesign', ['--force', '--sign', identity, '--timestamp=none', file]);
  }
  const bundle = join(directory, '..', '..');
  if (existsSync(join(bundle, 'Contents', 'Info.plist'))) {
    run('codesign', ['--force', '--sign', identity, '--timestamp=none', bundle]);
  }
  return added;
}

/** Errors that make a closure fail. Empty means the directory is relocatable. */
export function verifyMacClosure(directory) {
  const errors = [];
  let files;
  try { files = machos(directory); } catch (error) { return [`unreadable ${directory}: ${error.message}`]; }
  if (!files.length) return [`no arm64 Mach-O files in ${directory}`];
  for (const file of files) {
    if (architecture(file) !== 'arm64') errors.push(`${file} is not arm64`);
    const paths = rpaths(file);
    for (const path of paths) {
      if (path.startsWith('/')) errors.push(`${basename(file)} has absolute rpath ${path}`);
      if (![ '@loader_path', '@executable_path', '@loader_path/../Frameworks', '@executable_path/../Frameworks' ].includes(path) && !path.startsWith('@')) {
        errors.push(`${basename(file)} has rpath ${path}`);
      }
    }
    for (const dep of dependencies(file)) {
      if (dep.startsWith('/') && !isSystemLibrary(dep)) errors.push(`${basename(file)} loads absolute ${dep}`);
      if (dep.startsWith('@loader_path/') || dep.startsWith('@executable_path/')) {
        const name = basename(dep);
        if (!existsSync(join(directory, name)) && !existsSync(join(directory, '..', 'Frameworks', name))) {
          errors.push(`${basename(file)} missing bundled ${name}`);
        }
      }
      if (dep.startsWith('@rpath/')) {
        const name = basename(dep);
        const relative = paths.some(path => path === '@loader_path' || path === '@executable_path');
        if (!relative) errors.push(`${basename(file)} @rpath without @loader_path or @executable_path`);
        if (!existsSync(join(directory, name))) errors.push(`${basename(file)} @rpath ${name} is not beside the executable`);
      }
    }
    const signed = spawnSync('codesign', ['--verify', '--verbose=2', file], { encoding: 'utf8' });
    if (signed.status !== 0) errors.push(`${basename(file)} signature invalid: ${(signed.stderr || '').trim()}`);
  }
  return errors;
}

function rootsFromEnv() {
  return (process.env.EXACT_DYLIB_ROOTS || '').split(delimiter).filter(Boolean);
}

if (import.meta.main || process.argv[1]?.endsWith('close-closure.mjs')) {
  const [command, directory, ...rest] = process.argv.slice(2);
  const roots = [...rootsFromEnv()];
  for (let i = 0; i < rest.length; i++) if (rest[i] === '--root') roots.push(rest[++i]);
  if (command === 'verify') {
    const errors = verifyMacClosure(directory);
    if (errors.length) {
      for (const error of errors) console.error(error);
      process.exit(1);
    }
    console.log(`ok ${directory}`);
  } else if (command === 'close') {
    const identity = rest.includes('--sign') ? rest[rest.indexOf('--sign') + 1] : '-';
    const added = closeMacClosure(directory, { roots, identity });
    console.log(`closed ${directory} added=${added.join(',') || 'none'}`);
  } else {
    console.error('usage: close-closure.mjs verify|close <MacOS-dir> [--root dir] [--sign identity]');
    process.exit(2);
  }
}
