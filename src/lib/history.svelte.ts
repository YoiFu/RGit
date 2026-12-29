import { tick } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';
import { api, type CommitInfo, type LogQuery } from './api';
import { app } from './state.svelte';
import { t } from './i18n';
import { isFilterEmpty, parseSearch } from './utils';

const PAGE = 300;

class HistoryState {
  commits: CommitInfo[] = $state([]);
  loading = $state(false);
  done = $state(false);
  selected: string | null = $state(null);
  hidden = new SvelteSet<string>();
  /** Commits picked with Ctrl/Cmd+click (for cherry-picking several at once). */
  picked = new SvelteSet<string>();
  scrollTo: number | null = $state(null);
  private offset = 0;
  private token = 0;

  /** Row click: Ctrl/Cmd adds or removes the commit from the picked set, a plain click clears it. */
  click(e: MouseEvent, id: string) {
    const isMac = navigator.platform.toLowerCase().includes('mac');
    if (isMac ? e.metaKey : e.ctrlKey) {
      if (!this.picked.size && this.selected && this.selected !== id) this.picked.add(this.selected);
      if (this.picked.has(id)) this.picked.delete(id);
      else this.picked.add(id);
    } else this.picked.clear();
    this.selected = id;
  }

  isPicked(id: string) {
    return this.picked.size > 1 ? this.picked.has(id) : this.selected === id;
  }

  get filter() {
    return parseSearch(app.historyFilter);
  }

  get filtered() {
    return !isFilterEmpty(this.filter);
  }

  get graphMode() {
    return app.config.historyMode === 'graph';
  }

  private query(): LogQuery | null {
    const f = this.filter;
    const q: LogQuery = { text: f.text, author: f.author, path: f.path, since: f.since, until: f.until, limit: PAGE };
    if (f.ref) {
      q.refs = [f.ref];
    } else if (this.graphMode) {
      if (this.hidden.size) {
        q.refs = app.branches
          .filter((b) => !this.hidden.has(b.name))
          .map((b) => (b.remote ? `refs/remotes/${b.name}` : `refs/heads/${b.name}`));
        if (!q.refs.length) return null;
      } else {
        q.scope = 'all';
      }
    } else {
      q.scope = 'head';
    }
    return q;
  }

  async reload() {
    const my = ++this.token;
    this.offset = 0;
    this.done = false;
    this.loading = false;
    await this.load(my, true);
  }

  async more() {
    if (this.loading || this.done) return;
    await this.load(this.token, false);
  }

  private async load(my: number, reset: boolean) {
    const path = app.path;
    const q = this.query();
    if (!path || !q) {
      this.commits = [];
      this.done = true;
      return;
    }
    this.loading = true;
    try {
      const page = await api.log(path, { ...q, skip: reset ? 0 : this.offset });
      let extra: CommitInfo[] = [];
      const text = this.filter.text.trim();
      if (reset && /^[0-9a-f]{4,40}$/i.test(text)) {
        const hit = await api.log(path, { refs: [text], limit: 1 }).catch(() => []);
        extra = hit.filter((c) => c.id.startsWith(text.toLowerCase()) && !page.some((p) => p.id === c.id));
      }
      if (my !== this.token) return;
      this.offset = (reset ? 0 : this.offset) + page.length;
      this.commits = reset ? [...extra, ...page] : [...this.commits, ...page];
      this.done = page.length < PAGE;
      if (!this.selected || !this.commits.some((c) => c.id === this.selected)) {
        this.selected = this.commits[0]?.id ?? null;
      }
    } catch (e) {
      if (my === this.token) app.error(e);
    } finally {
      if (my === this.token) this.loading = false;
    }
  }

  /** Waits for the reload that a filter, mode or branch visibility change has scheduled. */
  private async settle() {
    await tick();
    while (this.loading) await new Promise((r) => setTimeout(r, 30));
  }

  /** Selects and scrolls to the commit HEAD points at, first clearing a search or showing the
   * current branch if either would hide it. */
  async revealHead() {
    const head = app.status?.headId;
    if (!head) return false;
    if (app.historyFilter) app.historyFilter = '';
    const cur = app.branches.find((b) => b.current);
    if (cur && this.hidden.has(cur.name)) this.hidden.delete(cur.name);
    await this.settle();
    if (this.graphMode && this.hidden.size && !this.commits.some((c) => c.id === head)) {
      // Detached HEAD that no visible branch reaches.
      this.hidden.clear();
      await this.settle();
    }
    const ok = await this.reveal(head);
    if (!ok) app.toast(t('history.headNotFound'));
    return ok;
  }

  /** Graph shows only the current branch (and its upstream). */
  async onlyCurrent() {
    const cur = app.branches.find((b) => b.current);
    if (!cur) return;
    const keep = new Set([cur.name, cur.upstream]);
    this.hidden.clear();
    for (const b of app.branches) if (!keep.has(b.name)) this.hidden.add(b.name);
    await this.revealHead();
  }

  /** Switches to History and selects a commit, clearing filters or searching for it by hash
   * when the current view does not contain it. */
  async revealCommit(id: string) {
    app.tab = 'history';
    await this.settle();
    if (await this.reveal(id)) return true;
    if (app.historyFilter) app.historyFilter = '';
    if (this.hidden.size) this.hidden.clear();
    await this.settle();
    if (await this.reveal(id)) return true;
    app.historyFilter = id;
    await this.settle();
    const ok = await this.reveal(id);
    if (!ok) app.toast(t('blame.commitNotFound'));
    return ok;
  }

  /** Selects a commit and scrolls to it, loading more pages if it is not loaded yet. */
  async reveal(id: string) {
    for (let i = 0; i < 20; i++) {
      const idx = this.commits.findIndex((c) => c.id === id);
      if (idx >= 0) {
        this.selected = id;
        this.scrollTo = idx;
        return true;
      }
      if (this.done) break;
      await this.more();
    }
    return false;
  }
}

export const history = new HistoryState();
