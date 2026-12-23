/** Applied while typing: spaces and characters Git forbids become '-', everything lower case. */
export function branchifyLive(input: string): string {
  return input
    .toLowerCase()
    .replace(/[\s~^:?*[\]\\\x00-\x1f\x7f]+/g, '-')
    .replace(/@\{/g, '-')
    .replace(/\.{2,}/g, '.')
    .replace(/\/{2,}/g, '/')
    .replace(/-{2,}/g, '-');
}

/** Applied on submit: also strips separators Git rejects at the start or end. */
export function branchifyFinal(input: string): string {
  return branchifyLive(input)
    .split('/')
    .map((part) => part.replace(/^[-.]+/, '').replace(/[-.]+$/, '').replace(/\.lock$/, ''))
    .filter(Boolean)
    .join('/');
}

export function relativeTime(seconds: number, lang: string): string {
  const diff = seconds - Date.now() / 1000;
  const rtf = new Intl.RelativeTimeFormat(lang, { numeric: 'auto' });
  const abs = Math.abs(diff);
  if (abs < 60) return rtf.format(Math.round(diff), 'second');
  if (abs < 3600) return rtf.format(Math.round(diff / 60), 'minute');
  if (abs < 86400) return rtf.format(Math.round(diff / 3600), 'hour');
  if (abs < 86400 * 30) return rtf.format(Math.round(diff / 86400), 'day');
  if (abs < 86400 * 365) return rtf.format(Math.round(diff / (86400 * 30)), 'month');
  return rtf.format(Math.round(diff / (86400 * 365)), 'year');
}

export function fullDate(seconds: number, lang: string): string {
  return new Date(seconds * 1000).toLocaleString(lang);
}

export interface SearchFilter {
  text: string;
  author: string;
  path: string;
  since: string;
  until: string;
  ref: string;
}

const KEYS = ['author', 'path', 'since', 'until', 'ref'] as const;

/** Parses `fix login author:"Jane Doe" path:src/ since:2024-01-01` into structured filters. */
export function parseSearch(q: string): SearchFilter {
  const f: SearchFilter = { text: '', author: '', path: '', since: '', until: '', ref: '' };
  const words: string[] = [];
  const re = /(\w+):("([^"]*)"|\S+)|"([^"]*)"|(\S+)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(q))) {
    const key = m[1]?.toLowerCase() as (typeof KEYS)[number] | undefined;
    if (key && (KEYS as readonly string[]).includes(key)) {
      f[key] = m[3] ?? m[2];
    } else {
      words.push(m[4] ?? m[0]);
    }
  }
  f.text = words.join(' ');
  return f;
}

export function isFilterEmpty(f: SearchFilter): boolean {
  return !f.text && !f.author && !f.path && !f.since && !f.until && !f.ref;
}

export function basename(p: string): string {
  const parts = p.split(/[\\/]/);
  return parts[parts.length - 1] || p;
}

export function dirname(p: string): string {
  const i = Math.max(p.lastIndexOf('/'), p.lastIndexOf('\\'));
  return i > 0 ? p.slice(0, i) : '';
}

export function joinPath(dir: string, name: string): string {
  const sep = dir.includes('\\') ? '\\' : '/';
  return dir.replace(/[\\/]+$/, '') + sep + name;
}

export function repoNameFromUrl(url: string): string {
  const clean = url.trim().replace(/[\\/]+$/, '').replace(/\.git$/, '');
  return basename(clean.replace(/:/g, '/'));
}
