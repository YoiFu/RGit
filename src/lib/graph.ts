import type { CommitInfo } from './api';

export type SegType = 'in' | 'out' | 'through';

export interface Seg {
  type: SegType;
  from: number;
  to: number;
  color: number;
}

export interface GraphRow {
  col: number;
  color: number;
  segs: Seg[];
}

/**
 * Assigns each commit a lane. Commits must be ordered children-before-parents (git --date-order).
 * A lane keeps its color while it continues; a newly opened lane (branch tip or merged branch)
 * takes the next color so forks stand out from the branch they came from.
 */
export function computeGraph(commits: CommitInfo[]): { rows: GraphRow[]; width: number } {
  const lanes: (string | null)[] = [];
  const colors: number[] = [];
  let nextColor = 0;
  let width = 1;
  const rows: GraphRow[] = [];

  const alloc = (id: string) => {
    let i = lanes.indexOf(null);
    if (i < 0) {
      i = lanes.length;
      lanes.push(null);
    }
    lanes[i] = id;
    colors[i] = nextColor++;
    return i;
  };

  for (const c of commits) {
    const before = lanes.slice();
    const beforeColors = colors.slice();
    let col = lanes.indexOf(c.id);
    if (col < 0) col = alloc(c.id);
    const color = colors[col];
    const segs: Seg[] = [];

    for (let j = 0; j < before.length; j++) {
      if (before[j] === c.id) {
        segs.push({ type: 'in', from: j, to: col, color: beforeColors[j] });
        if (j !== col) lanes[j] = null;
      } else if (before[j] !== null) {
        segs.push({ type: 'through', from: j, to: j, color: beforeColors[j] });
      }
    }

    const [first, ...rest] = c.parents;
    if (first === undefined) {
      lanes[col] = null;
    } else {
      const existing = lanes.indexOf(first);
      if (existing >= 0 && existing !== col) {
        lanes[col] = null;
        segs.push({ type: 'out', from: col, to: existing, color: colors[existing] });
      } else {
        lanes[col] = first;
        segs.push({ type: 'out', from: col, to: col, color });
      }
    }
    for (const p of rest) {
      let k = lanes.indexOf(p);
      if (k < 0) k = alloc(p);
      segs.push({ type: 'out', from: col, to: k, color: colors[k] });
    }

    while (lanes.length && lanes[lanes.length - 1] === null) {
      lanes.pop();
      colors.pop();
    }
    width = Math.max(width, before.length, lanes.length, col + 1);
    rows.push({ col, color, segs });
  }
  return { rows, width };
}

export interface RefLabel {
  name: string;
  kind: 'head' | 'local' | 'remote' | 'tag';
}

export function parseRefs(refs: string[], remoteNames: Set<string>): RefLabel[] {
  const out: RefLabel[] = [];
  for (const r of refs) {
    if (r.startsWith('tag: ')) out.push({ name: r.slice(5), kind: 'tag' });
    else if (r.startsWith('HEAD -> ')) out.push({ name: r.slice(8), kind: 'head' });
    else if (r === 'HEAD') out.push({ name: 'HEAD', kind: 'head' });
    else if (r.endsWith('/HEAD')) continue;
    else if (remoteNames.has(r.split('/')[0]) && r.includes('/')) out.push({ name: r, kind: 'remote' });
    else out.push({ name: r, kind: 'local' });
  }
  return out;
}
