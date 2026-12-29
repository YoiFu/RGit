<script lang="ts" module>
  export interface MiniCommit {
    x: number;
    /** Short text under the dot. */
    label?: string;
    /** Newly created by the operation: drawn with a glow. */
    fresh?: boolean;
    /** The commit the operation is about: drawn with a ring. */
    mark?: boolean;
    /** Where the branch points to after the operation. */
    head?: boolean;
  }

  export interface MiniRow {
    name: string;
    color: string;
    commits: MiniCommit[];
    /** Branches off another row at that row's x. */
    fork?: { row: number; x: number };
  }

  /** Extra connection [fromRow, fromX, toRow, toX]; dashed when `copy` (a cherry-pick copy). */
  export type MiniEdge = [number, number, number, number, 'copy'?];
</script>

<script lang="ts">
  // Small horizontal "before / after" pictures: one line per branch, newest on the right.
  let { rows, edges = [], dx = 36 }: { rows: MiniRow[]; edges?: MiniEdge[]; dx?: number } = $props();

  const ox = $derived(Math.max(...rows.map((r) => r.name.length)) * 6.4 + 14);
  const oy = 12;
  const dy = 30;
  const P = (r: number, x: number): [number, number] => [ox + x * dx, oy + r * dy];
  const maxX = $derived(Math.max(0, ...rows.flatMap((r) => r.commits.map((c) => c.x))));
  const w = $derived(ox + maxX * dx + 30);
  const h = $derived(oy + (rows.length - 1) * dy + 24);

  function curve(a: [number, number], b: [number, number]) {
    return `M${a[0]} ${a[1]} C${a[0] + dx * 0.6} ${a[1]}, ${b[0] - dx * 0.6} ${b[1]}, ${b[0]} ${b[1]}`;
  }
</script>

<svg width={w} height={h} viewBox="0 0 {w} {h}" aria-hidden="true">
  {#each rows as r, ri (ri)}
    <text class="name" x="0" y={oy + ri * dy + 4} style:fill={r.color}>{r.name}</text>
    {#if r.fork && r.commits.length}
      <path d={curve(P(r.fork.row, r.fork.x), P(ri, r.commits[0].x))} style:stroke={r.color} />
    {/if}
    {#each r.commits.slice(1) as c, i (i)}
      {@const a = P(ri, r.commits[i].x)}
      {@const b = P(ri, c.x)}
      <line x1={a[0]} y1={a[1]} x2={b[0]} y2={b[1]} style:stroke={r.color} />
    {/each}
  {/each}
  {#each edges as [r1, x1, r2, x2, kind], i (i)}
    <path d={curve(P(r1, x1), P(r2, x2))} style:stroke={kind === 'copy' ? 'var(--muted)' : rows[r1].color} stroke-dasharray={kind === 'copy' ? '3 3' : undefined} />
  {/each}
  {#each rows as r, ri (ri)}
    {#each r.commits as c, i (i)}
      {@const [x, y] = P(ri, c.x)}
      {#if c.fresh}<circle cx={x} cy={y} r="10" style:fill={r.color} opacity="0.22" />{/if}
      {#if c.mark}<circle cx={x} cy={y} r="9.5" fill="none" stroke="#e3b341" stroke-width="2" />{/if}
      <circle cx={x} cy={y} r="5.5" style:fill={r.color} style:stroke={c.head ? 'var(--text)' : 'none'} stroke-width="2" />
      {#if c.label}<text x={x} y={y + 19} text-anchor="middle">{c.label}</text>{/if}
    {/each}
  {/each}
</svg>

<style>
  svg {
    display: block;
    overflow: visible;
    flex: none;
  }
  path,
  line {
    fill: none;
    stroke-width: 2;
  }
  text {
    font-size: 10.5px;
    fill: var(--muted);
  }
  text.name {
    font-size: 11px;
    font-weight: 600;
  }
</style>
