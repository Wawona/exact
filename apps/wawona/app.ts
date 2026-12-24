// Wawona Exact chrome. Machines catalog owned by rust wawona-data on native
// hosts; this module mirrors that store for the web bake (#67 Exact M3).
import type { Answer, Sources } from './app.contract.d.ts';

export const appId = 'com.aspauldingcode.wawona.exact';
export const grants = '';

type Machine = {
  id: string;
  name: string;
  subtitle: string;
  kind: string;
  scope: string;
  summary: string;
  icon: string;
  thumbnail: string;
  running: boolean;
  pinned: boolean;
  tag: string;
  notes: string;
  host: string;
  user: string;
  port: string;
  decorations: string;
  openIn: string;
  machineType: string;
};

function withChrome(m: Partial<Machine> & Pick<Machine, 'id' | 'name' | 'subtitle' | 'kind' | 'scope' | 'summary' | 'icon' | 'thumbnail' | 'running' | 'pinned' | 'tag'>): Machine {
  return {
    notes: m.notes ?? m.summary,
    host: m.host ?? '',
    user: m.user ?? '',
    port: m.port ?? '22',
    decorations: m.decorations ?? 'default',
    openIn: m.openIn ?? '',
    machineType: m.machineType ?? '',
    ...m,
  };
}

// Host-Wayland remotes (same seed as wawona-data profiles.rs).
const seed: Array<Partial<Machine> & Pick<Machine, 'id' | 'name' | 'subtitle' | 'kind' | 'scope' | 'summary' | 'icon' | 'thumbnail' | 'running' | 'pinned' | 'tag'>> = [
  {
    id: 'apple-container',
    name: 'Apple Container',
    subtitle: 'Apple Container · bridge',
    kind: 'REMOTE',
    scope: 'CONTAINER',
    summary:
      'Linux Wayland apps in Apple Container. Guest agent publishes the bridge socket; host presents toplevels.',
    icon: 'symbol:shippingbox',
    thumbnail: 'assets/thumbs/vm.png',
    running: false,
    pinned: true,
    tag: 'Local',
  },
  {
    id: 'desk',
    name: 'Desktop Linux',
    subtitle: 'pairing helper · bridge',
    kind: 'REMOTE',
    scope: 'HELPER',
    summary:
      'Trusted Linux desktop runs the pairing helper. Wayland guests stream over Wawona bridge.',
    icon: 'symbol:desktopcomputer',
    thumbnail: 'assets/thumbs/native.png',
    running: false,
    pinned: true,
    tag: 'Home',
  },
  {
    id: 'laptop',
    name: 'Travel laptop',
    subtitle: 'wawona-bridge · socket',
    kind: 'REMOTE',
    scope: 'BRIDGE',
    summary: 'Direct bridge control socket on a remote host you already paired.',
    icon: 'symbol:laptopcomputer',
    thumbnail: 'assets/thumbs/vm.png',
    running: false,
    pinned: false,
    tag: 'Work',
  },
  {
    id: 'lab',
    name: 'Lab box',
    subtitle: 'ssh · bridge advanced',
    kind: 'REMOTE',
    scope: 'SSH',
    summary: 'Advanced: SSH reachability then bridge tunnel. Power users only.',
    icon: 'symbol:link',
    thumbnail: 'assets/thumbs/term.png',
    running: false,
    pinned: false,
    tag: 'Remote',
  },
];

let profiles: Machine[] = seed.map((m) => withChrome({ ...m }));

function ack(name: string) {
  return { name };
}

/** Product MachineFuzzySearch.fzfScore (web mirror of wawona-data fuzzy). */
function fzfScore(pattern: string, candidate: string): number | null {
  if (!pattern) return 0;
  const p = Array.from(pattern.toLowerCase());
  const c = Array.from(candidate.toLowerCase());
  if (p.length > c.length) return null;
  const boundary = new Set([' ', '_', '-', '/', '.', ':']);
  let score = 0;
  let pi = 0;
  let ci = 0;
  let lastMatch = -1;
  while (pi < p.length && ci < c.length) {
    if (p[pi] === c[ci]) {
      score += 8;
      if (lastMatch >= 0) {
        const gap = ci - lastMatch - 1;
        score += gap === 0 ? 14 : -Math.min(gap, 10);
      }
      if (ci === 0) score += 10;
      else if (boundary.has(c[ci - 1]!)) score += 9;
      lastMatch = ci;
      pi += 1;
    }
    ci += 1;
  }
  return pi === p.length ? score : null;
}

/** Name + tag first; subtitle = application/command fallback lane. */
function searchableText(m: Machine): string {
  return `${m.name} ${m.tag} ${m.subtitle} ${m.kind} ${m.scope} ${m.summary}`.toLowerCase();
}

function machineScore(m: Machine, query: string): number | null {
  const trimmed = query.trim();
  if (!trimmed) return 0;
  const hay = searchableText(m);
  let total = 0;
  for (const term of trimmed.split(/\s+/).filter(Boolean)) {
    const s = fzfScore(term.toLowerCase(), hay);
    if (s === null) return null;
    total += s;
  }
  return total;
}

function matchNameParts(name: string, query: string) {
  const needle = Array.from(query.trim().toLowerCase().replace(/\s+/g, ''));
  const parts: { i: number; ch: string; hit: boolean }[] = [];
  let needleIndex = 0;
  const chars = Array.from(name);
  for (let i = 0; i < chars.length; i++) {
    const ch = chars[i]!;
    let hit = false;
    if (needleIndex < needle.length && ch.toLowerCase() === needle[needleIndex]) {
      hit = true;
      needleIndex += 1;
    }
    parts.push({ i, ch, hit });
  }
  return parts;
}

type Store = Parameters<Answer>[2];
type Storage = Parameters<Answer>[3];
type Native = Parameters<Answer>[4];
const sources = {
  machineProfiles() {
    return profiles.map((m) => withChrome({ ...m }));
  },
  machineTags() {
    return [
      { id: 'tag-work', name: 'Work', colorHex: '007AFF' },
      { id: 'tag-personal', name: 'Personal', colorHex: '34C759' },
      { id: 'tag-production', name: 'Production', colorHex: 'FF3B30' },
    ];
  },
  machineTagCreate([name]: [string, string]) {
    return ack(String(name));
  },
  machineTagAssign([id]: [string, string, string]) {
    return ack(String(id));
  },
  machineProfilePut([
    id,
    name,
    subtitle,
    kind,
    scope,
    summary,
    icon,
    thumbnail,
    running,
    pinned,
    tag,
  ]: [
    string,
    string,
    string,
    string,
    string,
    string,
    string,
    string,
    boolean,
    boolean,
    string,
  ]) {
    if (!id || !String(name).trim()) throw new Error('machine id and name are required');
    const row: Machine = {
      id: String(id),
      name: String(name),
      subtitle: String(subtitle),
      kind: String(kind),
      scope: String(scope),
      summary: String(summary),
      icon: String(icon),
      thumbnail: String(thumbnail),
      running: Boolean(running),
      pinned: Boolean(pinned),
      tag: String(tag),
      notes: String(summary),
      host: '',
      user: '',
      port: '22',
      decorations: 'default',
      openIn: '',
      machineType: '',
    };
    const i = profiles.findIndex((m) => m.id === row.id);
    if (i >= 0) profiles[i] = row;
    else profiles.push(row);
    return ack(row.id);
  },
  machineProfileDelete([id]: [string]) {
    const key = String(id);
    profiles = profiles.filter((m) => m.id !== key);
    return ack(key);
  },
  machineProfilePatch([id, field, value]: [string, string, string]) {
    const key = String(id);
    const f = String(field);
    const raw = String(value);
    if (f === 'running' && key === '*') {
      const on = raw === 'true';
      profiles = profiles.map((m) => ({ ...m, running: on }));
      return ack('*');
    }
    const i = profiles.findIndex((m) => m.id === key);
    if (i < 0) throw new Error(`unknown machine ${key}`);
    if (f === 'running') profiles[i] = { ...profiles[i], running: raw === 'true' };
    else if (f === 'pinned') profiles[i] = { ...profiles[i], pinned: raw === 'true' };
    else if (f === 'tag') profiles[i] = { ...profiles[i], tag: raw };
    else if (f === 'notes') profiles[i] = { ...profiles[i], notes: raw };
    else if (f === 'host') profiles[i] = { ...profiles[i], host: raw };
    else if (f === 'user') profiles[i] = { ...profiles[i], user: raw };
    else if (f === 'port') profiles[i] = { ...profiles[i], port: raw };
    else if (f === 'decorations') profiles[i] = { ...profiles[i], decorations: raw };
    else if (f === 'openIn') profiles[i] = { ...profiles[i], openIn: raw };
    else if (f === 'machineType') profiles[i] = { ...profiles[i], machineType: raw };
    else throw new Error(`unknown patch field ${f}`);
    return ack(key);
  },
  machineSearchHits([query]: [string]) {
    const q = String(query ?? '');
    if (!q.trim()) return [];
    return profiles
      .map((m) => {
        const score = machineScore(m, q);
        return score === null ? null : { id: m.id, score };
      })
      .filter((h): h is { id: string; score: number } => h !== null)
      .sort((a, b) => {
        if (b.score !== a.score) return b.score - a.score;
        const left = profiles.find((m) => m.id === a.id)?.name ?? '';
        const right = profiles.find((m) => m.id === b.id)?.name ?? '';
        return left.localeCompare(right, undefined, { sensitivity: 'base' });
      });
  },
  matchNameHighlights([query]: [string]) {
    const q = String(query ?? '');
    if (!q.trim()) return [];
    return profiles.map((m) => ({ id: m.id, parts: matchNameParts(m.name, q) }));
  },
} as unknown as Sources;
export const answer: Answer = (source, args, store, storage, native) =>
  sources[source](args, store, storage, native);
