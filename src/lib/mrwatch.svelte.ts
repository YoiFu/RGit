import { app } from './state.svelte';
import { api, type ForgeTarget } from './api';
import { t } from './i18n';
import type { MrEvent, MrWatchConfig } from './mrwatch-config';

export { MR_EVENTS, type MrEvent } from './mrwatch-config';

/** One MR as the server reports it at one moment. */
export interface WatchedMr {
  key: string;
  kind: 'gitlab' | 'github';
  host: string;
  project: string;
  number: number;
  title: string;
  url: string;
  author: string;
  target: string;
  /** "mine" = I opened it; "review" = I was asked to review it. */
  role: 'mine' | 'review';
  state: 'open' | 'merged' | 'closed';
  mergedBy: string | null;
  draft: boolean;
  approvedBy: string[];
  approvalsNeeded: number;
  changesBy: string[];
  comments: number;
  lastCommenter: string | null;
  pipeline: 'passed' | 'failed' | 'running' | null;
  conflicts: boolean;
  /** Latest commit: a change means new commits were pushed. */
  head: string;
  requestedBy: string | null;
}

export interface MrNews {
  kind: MrEvent;
  who: string | null;
  count: number;
}

/** What changed between two looks at the same MR. */
export function diffMr(prev: WatchedMr | undefined, next: WatchedMr): MrNews[] {
  if (!prev) return next.role === 'review' ? [{ kind: 'review', who: next.requestedBy ?? next.author, count: 1 }] : [];
  const out: MrNews[] = [];
  for (const who of next.approvedBy) if (!prev.approvedBy.includes(who)) out.push({ kind: 'approved', who, count: 1 });
  for (const who of next.changesBy) if (!prev.changesBy.includes(who)) out.push({ kind: 'changes', who, count: 1 });
  if (next.comments > prev.comments) out.push({ kind: 'comment', who: next.lastCommenter, count: next.comments - prev.comments });
  if (next.pipeline !== prev.pipeline && next.pipeline === 'failed') out.push({ kind: 'pipelineFailed', who: null, count: 1 });
  if (next.pipeline !== prev.pipeline && next.pipeline === 'passed') out.push({ kind: 'pipelinePassed', who: null, count: 1 });
  if (next.conflicts && !prev.conflicts) out.push({ kind: 'conflicts', who: null, count: 1 });
  if (next.head && prev.head && next.head !== prev.head) out.push({ kind: 'commits', who: next.author, count: 1 });
  if (next.state !== 'open' && prev.state === 'open') out.push({ kind: 'closed', who: next.mergedBy, count: 1 });
  return out;
}

/** Merges new events into what is already unread: "2 new comments", not two lines. */
function addNews(list: MrNews[], add: MrNews[]): MrNews[] {
  const out = list.map((n) => ({ ...n }));
  for (const n of add) {
    const same = out.find((o) => o.kind === n.kind && (n.kind === 'comment' || n.kind === 'commits' || o.who === n.who));
    if (same && n.kind === 'commits') continue;
    if (same && n.kind === 'comment') {
      same.count += n.count;
      if (n.who && same.who !== n.who) same.who = null;
    } else if (!same) out.push(n);
  }
  return out;
}

export function newsText(list: MrNews[]): string {
  return list
    .map((n) => {
      switch (n.kind) {
        case 'approved': return t('mrw.news.approved', { who: n.who ?? '?' });
        case 'changes': return t('mrw.news.changes', { who: n.who ?? '?' });
        case 'comment':
          return n.count === 1 && n.who ? t('mrw.news.comment', { who: n.who }) : t('mrw.news.comments', { n: n.count });
        case 'review': return t('mrw.news.review', { who: n.who ?? '?' });
        case 'pipelineFailed': return t('mrw.news.pipelineFailed');
        case 'pipelinePassed': return t('mrw.news.pipelinePassed');
        case 'conflicts': return t('mrw.news.conflicts');
        case 'commits': return t('mrw.news.commits');
        case 'closed': return n.who ? t('mrw.news.merged', { who: n.who }) : t('mrw.news.closed');
      }
    })
    .join(' · ');
}

// ---------------------------------------------------------------- demo data

const PEOPLE = ['Anna', 'Minh', 'Linh', 'Khoa', 'Trang'];

function mock(p: Partial<WatchedMr> & Pick<WatchedMr, 'project' | 'number' | 'title' | 'role'>): WatchedMr {
  const kind = p.kind ?? 'gitlab';
  const host = kind === 'gitlab' ? 'gitlab.example.com' : 'github.com';
  const path = kind === 'gitlab' ? `team/${p.project}/-/merge_requests/${p.number}` : `team/${p.project}/pull/${p.number}`;
  return {
    key: `${host}/${p.project}/${p.number}`,
    kind,
    host,
    url: `https://${host}/${path}`,
    author: 'you',
    target: 'main',
    state: 'open',
    mergedBy: null,
    draft: false,
    approvedBy: [],
    approvalsNeeded: 1,
    changesBy: [],
    comments: 0,
    lastCommenter: null,
    pipeline: 'passed',
    conflicts: false,
    head: 'a1',
    requestedBy: null,
    ...p,
  };
}

function demoStart(): WatchedMr[] {
  return [
    mock({ project: 'shop-web', number: 142, title: 'Add shipping step to checkout', role: 'mine', target: 'release/v0.8', approvalsNeeded: 2, comments: 4, lastCommenter: 'Anna' }),
    mock({ project: 'shop-api', number: 87, title: 'Fix coupon rounding', role: 'mine', comments: 1, pipeline: 'running' }),
    mock({ project: 'shop-web', number: 139, title: 'Update payment SDK', role: 'mine', draft: true, approvalsNeeded: 2, pipeline: 'running' }),
    mock({ project: 'shop-web', number: 136, title: 'Hotfix login redirect', role: 'mine', target: 'release/v0.8', approvedBy: ['Minh'], comments: 2 }),
    mock({ project: 'shop-mobile', number: 58, title: 'Refactor cart store', role: 'review', kind: 'github', author: 'Linh', target: 'develop', comments: 3 }),
    mock({ project: 'infra', number: 31, title: 'Bump lodash to 4.17.22', role: 'review', author: 'Khoa', requestedBy: 'Khoa' }),
  ];
}

/** The second look: a few things happened since the first one. */
function demoSecond(list: WatchedMr[]): WatchedMr[] {
  return list.map((m) => {
    if (m.number === 142) return { ...m, approvedBy: ['Anna'], comments: m.comments + 2, lastCommenter: 'Anna' };
    if (m.number === 87) return { ...m, pipeline: 'failed' as const };
    if (m.number === 136) return { ...m, state: 'merged' as const, mergedBy: 'Minh' };
    return m;
  });
}

let demoCount = 0;

/** Later looks: one random thing happens each time. */
function demoNext(list: WatchedMr[]): WatchedMr[] {
  const open = list.filter((m) => m.state === 'open');
  const pick = <T>(a: T[]) => a[Math.floor(Math.random() * a.length)];
  const who = pick(PEOPLE);
  const roll = Math.random();
  if (roll < 0.12) {
    demoCount++;
    return [
      ...list,
      mock({ project: pick(['shop-web', 'shop-api', 'infra']), number: 200 + demoCount, title: pick(['Add order export', 'Speed up search', 'Clean up logging', 'Fix date picker']), role: 'review', author: who, requestedBy: who }),
    ];
  }
  const m = pick(open);
  if (!m) return list;
  const next = { ...m };
  if (roll < 0.45) {
    next.comments++;
    next.lastCommenter = who;
  } else if (roll < 0.6 && m.role === 'mine' && next.approvedBy.length < next.approvalsNeeded) {
    const by = PEOPLE.find((p) => !next.approvedBy.includes(p))!;
    next.approvedBy = [...next.approvedBy, by];
  } else if (roll < 0.68 && m.role === 'mine') {
    next.changesBy = [...new Set([...next.changesBy, who])];
  } else if (roll < 0.8) {
    next.pipeline = next.pipeline === 'failed' ? 'passed' : Math.random() < 0.5 ? 'failed' : 'passed';
  } else if (roll < 0.88) {
    next.head = Math.random().toString(16).slice(2, 10);
    next.pipeline = 'running';
  } else if (roll < 0.94) {
    next.conflicts = !next.conflicts;
  } else {
    next.state = 'merged';
    next.mergedBy = who;
  }
  return list.map((x) => (x.key === m.key ? next : x));
}

// ---------------------------------------------------------------- store

const SAVE_KEY = 'rgit.mrwatch.v1';
const DEMO_KEY = 'rgit.mrwatch.demo';
const DEMO_HOST = 'demo';

interface Saved {
  byHost: Record<string, WatchedMr[]>;
  news: Record<string, MrNews[]>;
  okAt: Record<string, number>;
}

function iso(ms: number) {
  return new Date(ms).toISOString().replace(/\.\d+Z$/, 'Z');
}

class MrWatch {
  /** Made-up MRs instead of the servers; only offered when running from source. */
  demo = $state(import.meta.env.DEV && localStorage.getItem(DEMO_KEY) === '1');
  /** Last answer per account host. */
  byHost: Record<string, WatchedMr[]> = $state({});
  /** Unread news per MR key. */
  news: Record<string, MrNews[]> = $state({});
  /** Accounts whose last check failed: host → error. */
  errors: Record<string, string> = $state({});
  checking = $state(false);
  checkedAt: number | null = $state(null);
  private okAt: Record<string, number> = {};
  private looks = 0;
  private timer: ReturnType<typeof setInterval> | null = null;
  private onFocus = () => {
    if (this.cfg.enabled && !this.checking && (!this.checkedAt || Date.now() - this.checkedAt > 60_000)) this.check();
  };

  constructor() {
    try {
      const saved = JSON.parse(localStorage.getItem(SAVE_KEY) ?? 'null') as Saved | null;
      if (saved) {
        this.byHost = saved.byHost ?? {};
        this.news = saved.news ?? {};
        this.okAt = saved.okAt ?? {};
      }
    } catch {
      /* start fresh */
    }
  }

  get cfg(): MrWatchConfig {
    return app.config.mrWatch;
  }

  /** Connected GitLab/GitHub accounts. */
  get accounts(): ForgeTarget[] {
    return Object.entries(app.config.forgeAccounts)
      .filter(([, a]) => a.kind === 'gitlab' || a.kind === 'github')
      .map(([host, a]) => ({ kind: a.kind, host, scheme: a.scheme, project: '' }));
  }

  /** Whether the toolbar button shows at all. */
  get visible() {
    return this.cfg.enabled && (this.demo || this.accounts.length > 0);
  }

  get items(): WatchedMr[] {
    const hosts = this.demo ? [DEMO_HOST] : this.accounts.map((a) => a.host);
    return hosts.flatMap((h) => this.byHost[h] ?? []).filter((m) => m.state === 'open' || this.news[m.key]);
  }
  get mine() {
    return this.items.filter((m) => m.role === 'mine');
  }
  get toReview() {
    return this.items.filter((m) => m.role === 'review');
  }
  get inReview() {
    return this.mine.filter((m) => m.state === 'open').length;
  }
  get forYou() {
    return this.toReview.filter((m) => m.state === 'open').length;
  }
  get hasNews() {
    return this.items.some((m) => this.news[m.key]);
  }
  get failed() {
    return Object.keys(this.errors).length > 0;
  }

  start() {
    this.stop();
    if (this.cfg.enabled) this.check();
    this.timer = setInterval(() => {
      if (!this.cfg.enabled || this.checking) return;
      if (!this.checkedAt || Date.now() - this.checkedAt >= this.cfg.minutes * 60_000) this.check();
    }, 15_000);
    window.addEventListener('focus', this.onFocus);
  }

  stop() {
    if (this.timer) clearInterval(this.timer);
    this.timer = null;
    window.removeEventListener('focus', this.onFocus);
  }

  setDemo(on: boolean) {
    this.demo = on;
    localStorage.setItem(DEMO_KEY, on ? '1' : '0');
    this.looks = 0;
    if (!on) delete this.byHost[DEMO_HOST];
    this.check();
  }

  async check() {
    if (this.checking) return;
    this.checking = true;
    try {
      if (this.demo) await this.checkDemo();
      else await Promise.all(this.accounts.map((a) => this.checkHost(a)));
      this.checkedAt = Date.now();
      this.save();
    } finally {
      this.checking = false;
    }
  }

  private async checkHost(a: ForgeTarget) {
    const prev = this.byHost[a.host];
    const okAt = this.okAt[a.host];
    // Ask for MRs closed since the last good check (with a margin for clock differences).
    const since = prev && okAt ? iso(okAt - 15 * 60_000) : null;
    const startedAt = Date.now();
    try {
      const res = await api.forgeWatch(a, since);
      this.apply(a.host, prev, res.items);
      this.okAt[a.host] = startedAt;
      const { [a.host]: _, ...rest } = this.errors;
      this.errors = rest;
    } catch (e) {
      this.errors = { ...this.errors, [a.host]: String(e).replace(/^(TOKEN_INVALID|MISSING_SCOPE):\s*/, '') };
    }
  }

  private async checkDemo() {
    await new Promise((r) => setTimeout(r, 450));
    const prev = this.byHost[DEMO_HOST];
    if (this.looks === 0 || !prev) {
      const start = demoStart();
      this.apply(DEMO_HOST, undefined, start);
      this.apply(DEMO_HOST, start, demoSecond(start));
    } else this.apply(DEMO_HOST, prev, demoNext(prev));
    this.looks++;
  }

  /** prev undefined = first look at this account: only review requests count as news. */
  private apply(host: string, prev: WatchedMr[] | undefined, next: WatchedMr[]) {
    const before = new Map((prev ?? []).map((m) => [m.key, m]));
    const news = { ...this.news };
    for (const m of next) {
      const old = prev ? before.get(m.key) : m.role === 'mine' ? m : undefined;
      // A merged/closed MR seen for the first time (already read and dropped) brings no news.
      if (!old && m.state !== 'open') continue;
      const add = diffMr(old, m).filter((n) => this.cfg.events[n.kind] && !this.cfg.muted.includes(m.key));
      if (add.length) news[m.key] = addNews(news[m.key] ?? [], add);
    }
    // Keep merged/closed MRs only while they have something unread.
    const kept = next.filter((m) => m.state === 'open' || news[m.key]);
    const keys = new Set(kept.map((m) => m.key));
    for (const m of prev ?? []) if (!keys.has(m.key) && news[m.key]) delete news[m.key];
    this.byHost = { ...this.byHost, [host]: kept };
    this.news = news;
  }

  private save() {
    const byHost = { ...this.byHost };
    delete byHost[DEMO_HOST];
    const saved: Saved = { byHost, news: this.news, okAt: this.okAt };
    try {
      localStorage.setItem(SAVE_KEY, JSON.stringify(saved));
    } catch {
      /* storage full or blocked: lose only the unread state */
    }
  }

  read(key: string) {
    const { [key]: _, ...rest } = this.news;
    this.news = rest;
    this.save();
  }

  readAll() {
    for (const m of this.items) delete this.news[m.key];
    this.news = { ...this.news };
    this.save();
  }

  open(m: WatchedMr) {
    this.read(m.key);
    app.popover = null;
    if (m.host === DEMO_HOST || this.demo) app.toast(t('mrw.demoOpen', { url: m.url }), 'info', 5000);
    else api.openUrl(m.url).catch((e) => app.error(e));
  }

  toggleMute(key: string) {
    const muted = this.cfg.muted;
    app.config.mrWatch = { ...this.cfg, muted: muted.includes(key) ? muted.filter((k) => k !== key) : [...muted, key] };
    if (!muted.includes(key)) this.read(key);
  }

  title(key: string) {
    const m = Object.values(this.byHost).flat().find((x) => x.key === key);
    return m ? `${m.title} · ${m.project} ${m.kind === 'gitlab' ? '!' : '#'}${m.number}` : key;
  }

  resetDemo() {
    this.looks = 0;
    delete this.byHost[DEMO_HOST];
    this.check();
  }
}

export const mrWatch = new MrWatch();
