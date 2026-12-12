// Bundle-relative Mach-O closure for macOS apps.
// Identity is the load command or the library install name, not the filename.
// System libraries under /usr/lib and /System stay outside the bundle.
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, readdirSync, realpathSync, statSync } from 'node:fs';
import { basename, delimiter, dirname, join, normalize, resolve, sep } from 'node:path';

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

/** null when the file is not Mach-O. Every slice is returned, including the wrong ones. */
export function machoArchs(file) {
  const result = spawnSync('otool', ['-hv', file], { encoding: 'utf8' });
  if (result.status !== 0 || !result.stdout.includes('MH_MAGIC')) return null;
  const archs = [];
  if (/\bARM64\b/.test(result.stdout)) archs.push('arm64');
  if (/\bX86_64\b/.test(result.stdout)) archs.push('x86_64');
  return archs.length ? archs : ['unknown'];
}

function walk(dir, out = []) {
  if (!existsSync(dir)) return out;
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    let info;
    try { info = statSync(path); } catch { continue; }
    if (info.isDirectory()) walk(path, out);
    else if (info.isFile()) out.push(path);
  }
  return out;
}

/** LC_ID_DYLIB only. An executable's first load command is a dependency, not its identity. */
function installIdentity(file) {
  const result = spawnSync('otool', ['-D', file], { encoding: 'utf8' });
  if (result.status !== 0) return null;
  const lines = (result.stdout || '').trim().split('\n');
  if (lines.length < 2) return null;
  const id = lines[1].trim();
  return id || null;
}

/** One source whose install name is the load command. An exact existing path counts only for that path. */
export function resolveDependency(dep, roots) {
  if (existsSync(dep)) return { source: dep, identity: dep, matches: [dep] };
  const matches = [];
  const seen = new Set();
  for (const root of roots) {
    for (const file of walk(root)) {
      if (installIdentity(file) !== dep) continue;
      let real = file;
      try { real = realpathSync(file); } catch { /* keep the path that was found */ }
      if (seen.has(real)) continue;
      seen.add(real);
      matches.push(file);
    }
  }
  return { source: matches.length === 1 ? matches[0] : null, identity: dep, matches };
}

function contained(root, candidate) {
  const base = resolve(root);
  const path = resolve(candidate);
  return path === base || path.startsWith(base + sep);
}

function relativeRest(value, token) {
  let rest = value.slice(token.length);
  if (rest.startsWith('/')) rest = rest.slice(1);
  return rest;
}

function expandToken(token, base, dep) {
  if (!dep.startsWith(token)) return null;
  return normalize(join(base, relativeRest(dep, token)));
}

/** Where dyld would open a relative load command. Paths that leave the bundle are not successes. */
export function resolveRelative(file, dep, rpathList, exeDir, bundleRoot) {
  let candidates = [];
  const fromLoader = expandToken('@loader_path/', dirname(file), dep);
  const fromExe = expandToken('@executable_path/', exeDir, dep);
  if (fromLoader) candidates = [fromLoader];
  else if (fromExe) candidates = [fromExe];
  else if (dep.startsWith('@rpath/')) {
    const rest = dep.slice('@rpath/'.length);
    if (!rpathList.length) return { error: `${basename(file)} @rpath ${rest} has no rpath`, candidates: [] };
    for (const rpath of rpathList) {
      let base = null;
      if (rpath.startsWith('@loader_path')) base = normalize(join(dirname(file), relativeRest(rpath, '@loader_path')));
      else if (rpath.startsWith('@executable_path')) base = normalize(join(exeDir, relativeRest(rpath, '@executable_path')));
      else return { error: `${basename(file)} has rpath ${rpath}`, candidates: [] };
      candidates.push(normalize(join(base, rest)));
    }
  } else return { error: null, candidates: [] };
  const inside = [];
  const escaped = [];
  for (const candidate of candidates) {
    if (!contained(bundleRoot, candidate)) escaped.push(candidate);
    else if (existsSync(candidate)) inside.push(candidate);
  }
  if (escaped.length) return { error: `${basename(file)} load ${dep} escapes the bundle`, candidates };
  if (!inside.length) return { error: `${basename(file)} load ${dep} does not resolve inside the bundle`, candidates };
  return { error: null, candidates: inside };
}

function discover(bundleRoot) {
  return walk(bundleRoot).flatMap(file => {
    const archs = machoArchs(file);
    return archs ? [{ file, archs }] : [];
  });
}

export function closeMacClosure(directory, { roots = [], identity = '-', bundleRoot = null } = {}) {
  const root = bundleRoot || directory;
  const added = [];
  const seen = new Set();
  const destinations = new Map();
  const queue = discover(root).map(item => item.file);
  while (queue.length) {
    const file = queue.pop();
    if (seen.has(file)) continue;
    seen.add(file);
    for (const dep of dependencies(file)) {
      if (!dep.startsWith('/') || isSystemLibrary(dep)) continue;
      const resolved = resolveDependency(dep, roots);
      if (resolved.matches.length > 1) {
        throw new Error(`ambiguous dependency ${dep}: ${resolved.matches.join(', ')}`);
      }
      if (!resolved.source) throw new Error(`unresolved non-system library ${dep} required by ${file}`);
      const name = basename(dep);
      const previous = destinations.get(name);
      if (previous && previous !== dep) throw new Error(`destination ${name} claimed by ${previous} and ${dep}`);
      destinations.set(name, dep);
      const dest = join(directory, name);
      if (!existsSync(dest)) {
        copyFileSync(resolved.source, dest);
        added.push(name);
        queue.push(dest);
      }
    }
  }
  const files = discover(directory).map(item => item.file)
    .sort((a, b) => Number(basename(a).endsWith('.dylib')) - Number(basename(b).endsWith('.dylib')))
    .reverse();
  for (const file of files) {
    for (const dep of dependencies(file)) {
      if (!dep.startsWith('/') || isSystemLibrary(dep)) continue;
      const name = basename(dep);
      const dest = join(directory, name);
      if (!existsSync(dest)) throw new Error(`missing bundled ${name} for ${dep}`);
      run('install_name_tool', ['-change', dep, `@loader_path/${name}`, file]);
    }
    for (const path of rpaths(file)) {
      if (path.startsWith('/')) run('install_name_tool', ['-delete_rpath', path, file]);
    }
    if (!rpaths(file).includes('@loader_path')) run('install_name_tool', ['-add_rpath', '@loader_path', file]);
    const id = loadCommands(file)[0];
    const name = basename(file);
    if (name.endsWith('.dylib') && id && id.startsWith('/')) {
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

export function verifyMacClosure(directory, { bundleRoot = null, targetArch = 'arm64', requireSignature = true } = {}) {
  const contents = resolve(directory, '..');
  const detected = existsSync(join(contents, 'Info.plist')) || existsSync(join(contents, 'Frameworks'))
    ? resolve(directory, '..', '..') : directory;
  const root = bundleRoot || detected;
  const errors = [];
  const found = discover(root);
  if (!found.length) return [`no Mach-O files under ${root}`];
  const exe = found.find(item => basename(item.file) && !basename(item.file).includes('.') && item.file.includes(`${sep}MacOS${sep}`))
    || found.find(item => !basename(item.file).endsWith('.dylib'));
  const exeDir = exe ? dirname(exe.file) : directory;
  for (const { file, archs } of found) {
    if (!archs.includes(targetArch) || archs.some(arch => arch !== targetArch)) {
      errors.push(`${file} architecture ${archs.join(',')} is not ${targetArch}`);
    }
    const paths = rpaths(file);
    for (const path of paths) {
      if (path.startsWith('/')) errors.push(`${basename(file)} has absolute rpath ${path}`);
    }
    for (const dep of dependencies(file)) {
      if (isSystemLibrary(dep)) continue;
      if (dep.startsWith('/')) errors.push(`${basename(file)} loads absolute ${dep}`);
      if (dep.startsWith('@')) {
        const resolved = resolveRelative(file, dep, paths, exeDir, root);
        if (resolved.error) errors.push(resolved.error);
      }
    }
    if (requireSignature) {
      const signed = spawnSync('codesign', ['--verify', '--verbose=2', file], { encoding: 'utf8' });
      if (signed.status !== 0) errors.push(`${basename(file)} signature invalid: ${(signed.stderr || '').trim()}`);
    }
  }
  return errors;
}

export function enforceMacClosure(directory, options) {
  const errors = verifyMacClosure(directory, options);
  if (errors.length) throw new Error(`macOS dynamic library closure rejected:\n${errors.join('\n')}`);
  return errors;
}

if (import.meta.main || process.argv[1]?.endsWith('close-closure.mjs')) {
  const [command, directory, ...rest] = process.argv.slice(2);
  const roots = (process.env.EXACT_DYLIB_ROOTS || '').split(delimiter).filter(Boolean);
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
    enforceMacClosure(directory);
    console.log(`closed ${directory} added=${added.join(',') || 'none'}`);
  } else {
    console.error('usage: close-closure.mjs verify|close <MacOS-dir> [--root dir] [--sign identity]');
    process.exit(2);
  }
}
