import { app, type MenuItem } from './state.svelte';
import { t, type Key } from './i18n';
import { history } from './history.svelte';
import { basename, dirname } from './utils';

export type TourId =
  | 'basics'
  | 'changes'
  | 'diff'
  | 'branches'
  | 'history'
  | 'blame'
  | 'stash'
  | 'patch'
  | 'worktree'
  | 'shortcuts'
  | 'appearance'
  | 'pointer';

export interface TourStep {
  /** CSS selectors tried in order; the spotlight covers every element matching the first one that exists. */
  target?: string[];
  /** Spotlight only the first match instead of all of them. */
  first?: boolean;
  title: Key;
  body: () => string;
  /** The step points at repository UI; without an open repository it is shown in the middle with a hint. */
  needsRepo?: boolean;
  /** Opens the popover or dialog the step points into. Runs only when its needs are met. */
  enter?: () => void;
}

export interface TourDef {
  id: TourId;
  icon: string;
  name: Key;
  desc: Key;
  steps: TourStep[];
}

const HELP = ['[data-tour="help"]'];
const MODAL = '[role="dialog"][aria-modal="true"]';
const MENU = ['[role="menu"]'];
const FILE_ROW = ['[data-tour="changes-files"] .file.selected', '[data-tour="changes-files"] .file'];

/** A step whose title and body keys are `tour.<key>.title` and `tour.<key>.body`. */
function st(key: string, rest: Partial<TourStep> = {}): TourStep {
  return { title: `tour.${key}.title` as Key, body: () => t(`tour.${key}.body` as Key), ...rest };
}

const changesTab = () => (app.tab = 'changes');
const historyTab = () => (app.tab = 'history');

/**
 * Shows a context menu next to an element so a step can point into it. Items are display-only:
 * the overlay blocks clicks and actions are stripped anyway. The anchor may appear a moment
 * after the step starts (tab switch, popover), so look for it a few times.
 */
function showMenu(anchors: string[], items: () => MenuItem[]) {
  const seq = tour.seq;
  const attempt = (left: number) => {
    if (tour.seq !== seq) return;
    const el = anchors
      .map((s) => document.querySelector(s))
      .find((e) => !!e && e.getBoundingClientRect().width > 0);
    if (!el) {
      if (left > 0) setTimeout(() => attempt(left - 1), 50);
      return;
    }
    const r = el.getBoundingClientRect();
    app.menu = {
      x: Math.round(r.left + Math.min(48, r.width / 2)),
      y: Math.round(r.top + Math.min(r.height / 2, 16)),
      items: items().map((i) => (i.separator ? i : { label: i.label, danger: i.danger })),
    };
  };
  attempt(30);
}

function fileMenu() {
  const path = app.selectedFile ?? app.files[0]?.path ?? 'src/app.log';
  const name = basename(path);
  const dot = name.lastIndexOf('.');
  const ext = dot > 0 ? name.slice(dot) : '.log';
  const dir = dirname(path) || 'build';
  showMenu(FILE_ROW, () => [
    { label: t('changes.stage') },
    { separator: true },
    { label: t('changes.discardUnstaged'), danger: true },
    { separator: true },
    { label: t('changes.ignoreFile') },
    { label: t('changes.ignoreExt', { ext }) },
    { label: t('changes.ignoreFolder', { dir }) },
    { separator: true },
    { label: t('blame.open') },
    { label: t('changes.copyPath') },
    { label: t('common.reveal') },
    { label: t('common.openEditor') },
  ]);
}

function moreMenu() {
  showMenu(['[data-tour="changes-more"]'], () => [
    { label: t('changes.stageAll') },
    { label: t('changes.unstageAll') },
    { separator: true },
    { label: t('changes.stash') },
    { label: t('changes.stashes', { n: app.status?.stashCount ?? 0 }) },
    { label: t('cmd.applyPatch') },
    { separator: true },
    { label: t('changes.discardAll'), danger: true },
  ]);
}

function ensureCommit() {
  if (!history.selected && history.commits[0]) history.selected = history.commits[0].id;
}

/** The file the blame steps open: the selected one when it can be blamed, else the first that can. */
function blameTarget(): string | null {
  const ok = (k: string) => k !== 'untracked' && k !== 'deleted' && k !== 'added';
  const sel = app.files.find((f) => f.path === app.selectedFile);
  if (sel && ok(sel.kind)) return sel.path;
  return app.files.find((f) => ok(f.kind))?.path ?? null;
}

const pointerStep: TourStep = { target: HELP, title: 'tour.pointer.title', body: () => t('tour.pointer.body') };

const basics: TourDef = {
  id: 'basics',
  icon: 'play',
  name: 'tour.basics.name',
  desc: 'tour.basics.desc',
  steps: [
    { target: ['[data-tour="repo"]'], title: 'tour.b1.title', body: () => t('tour.b1.body') },
    { target: ['[data-tour="branch"]'], title: 'tour.b2.title', body: () => t('tour.b2.body'), needsRepo: true },
    { target: ['[data-tour="sync"]'], title: 'tour.b3.title', body: () => t('tour.b3.body'), needsRepo: true },
    {
      target: ['[data-tour="sidebar"]'],
      title: 'tour.b4.title',
      body: () => t('tour.b4.body'),
      needsRepo: true,
      enter: changesTab,
    },
    { target: ['[data-tour="main"]'], title: 'tour.b5.title', body: () => t('tour.b5.body'), needsRepo: true, enter: changesTab },
    { target: ['[data-tour="commit"]'], title: 'tour.b6.title', body: () => t('tour.b6.body'), needsRepo: true, enter: changesTab },
    { target: ['[data-tour="history-tab"]'], title: 'tour.b7.title', body: () => t('tour.b7.body'), needsRepo: true },
    { target: HELP, title: 'tour.b8.title', body: () => t('tour.b8.body') },
  ],
};

const changes: TourDef = {
  id: 'changes',
  icon: 'commit',
  name: 'tour.changes.name',
  desc: 'tour.changes.desc',
  steps: [
    st('c1', { target: ['[data-tour="changes-filter"]', '[data-tour="sidebar"]'], needsRepo: true, enter: changesTab }),
    st('c2', { target: ['[data-tour="changes-files"]'], needsRepo: true, enter: changesTab }),
    st('c3', { target: MENU, needsRepo: true, enter: () => (changesTab(), fileMenu()) }),
    st('c4', { target: MENU, needsRepo: true, enter: () => (changesTab(), moreMenu()) }),
    st('c5', { target: ['[data-tour="commit"]'], needsRepo: true, enter: changesTab }),
  ],
};

const diff: TourDef = {
  id: 'diff',
  icon: 'file',
  name: 'tour.diff.name',
  desc: 'tour.diff.desc',
  steps: [
    st('d1', { target: ['[data-tour="diff-header"]', '[data-tour="main"]'], needsRepo: true, enter: changesTab }),
    st('d2', { target: ['[data-tour="main"] .hunk-header', '[data-tour="main"]'], first: true, needsRepo: true, enter: changesTab }),
    st('d3', { target: ['[data-tour="diff-pick"]', '[data-tour="main"]'], needsRepo: true, enter: changesTab }),
  ],
};

const branches: TourDef = {
  id: 'branches',
  icon: 'branch',
  name: 'tour.branches.name',
  desc: 'tour.branches.desc',
  steps: [
    st('br1', { target: ['.popover', '[data-tour="branch"]'], needsRepo: true, enter: () => (app.popover = 'branch') }),
    st('br2', {
      target: MENU,
      needsRepo: true,
      enter: () => {
        app.popover = 'branch';
        showMenu(['[data-tour="branch-menu"] .item:not(.selected):not([data-tour])', '[data-tour="branch-menu"] .item'], () => [
          { label: t('branch.checkout') },
          { label: t('wt.checkoutNew') },
          { label: t('branch.createFrom') },
          { separator: true },
          { label: t('branch.rename') },
          { label: t('branch.delete'), danger: true },
        ]);
      },
    }),
    st('br3', { target: [MODAL], needsRepo: true, enter: () => app.openCreateBranch() }),
    st('br4', { target: ['[data-tour="sync"]'], needsRepo: true }),
  ],
};

const historyTour: TourDef = {
  id: 'history',
  icon: 'history',
  name: 'tour.history.name',
  desc: 'tour.history.desc',
  steps: [
    st('h1', { target: ['[data-tour="history-search"]'], needsRepo: true, enter: historyTab }),
    st('h2', { target: ['[data-tour="history-modes"]'], needsRepo: true, enter: historyTab }),
    st('h3', {
      target: ['[data-tour="history-branches"]'],
      body: () => t(history.graphMode ? 'tour.h3.body' : 'tour.h3.list'),
      needsRepo: true,
      enter: historyTab,
    }),
    st('h4', { target: ['[data-tour="commit-list"]'], needsRepo: true, enter: historyTab }),
    st('h5', { target: ['[data-tour="commit-detail"]'], needsRepo: true, enter: () => (historyTab(), ensureCommit()) }),
    st('h6', {
      target: MENU,
      needsRepo: true,
      enter: () => {
        historyTab();
        ensureCommit();
        showMenu(['.grow-row.selected', '.crow.selected', '.grow-row', '.crow'], () => [
          { label: t('history.copySha') },
          { label: t('branch.createFrom') },
          { label: t('wt.atCommit') },
          { label: t('history.createTag') },
        ]);
      },
    }),
  ],
};

const blame: TourDef = {
  id: 'blame',
  icon: 'user',
  name: 'tour.blame.name',
  desc: 'tour.blame.desc',
  steps: [
    st('bl1', { target: ['[data-tour="blame-btn"]', '[data-tour="diff-header"]'], needsRepo: true, enter: changesTab }),
    st('bl2', {
      target: ['[data-tour="blame-header"]'],
      needsRepo: true,
      enter: () => {
        const file = blameTarget();
        if (file) app.blame = { file, rev: null };
      },
    }),
    st('bl3', {
      target: ['[data-tour="blame-body"]'],
      needsRepo: true,
      enter: () => {
        const file = blameTarget();
        if (file) app.blame = { file, rev: null };
      },
    }),
    st('bl4'),
  ],
};

const stash: TourDef = {
  id: 'stash',
  icon: 'archive',
  name: 'tour.stash.name',
  desc: 'tour.stash.desc',
  steps: [
    st('s1', { target: MENU, needsRepo: true, enter: () => (changesTab(), moreMenu()) }),
    st('s2', {
      target: [MODAL],
      body: () => t(app.status?.stashCount ? 'tour.s2.body' : 'tour.s2.empty'),
      needsRepo: true,
      enter: () => (app.dialog = 'stashes'),
    }),
    st('s3', { target: MENU, needsRepo: true, enter: () => (changesTab(), fileMenu()) }),
    st('s4', { target: ['[data-tour="conflict"]'], needsRepo: true }),
  ],
};

const patch: TourDef = {
  id: 'patch',
  icon: 'patch',
  name: 'tour.patch.name',
  desc: 'tour.patch.desc',
  steps: [st('p1'), st('p2', { target: MENU, needsRepo: true, enter: () => (changesTab(), moreMenu()) }), st('p3')],
};

const worktree: TourDef = {
  id: 'worktree',
  icon: 'worktree',
  name: 'tour.wt.name',
  desc: 'tour.wt.desc',
  steps: [
    { title: 'tour.w1.title', body: () => t('tour.w1.body') },
    {
      target: ['[data-tour="wt-family"]'],
      title: 'tour.w2.title',
      body: () => t(app.worktrees.length > 1 ? 'tour.w2.body' : 'tour.w2.empty'),
      needsRepo: true,
      enter: () => (app.popover = 'repo'),
    },
    {
      target: ['[data-tour="wt-actions"]'],
      title: 'tour.w3.title',
      body: () => t('tour.w3.body', { cmd: t('wt.checkoutNew') }),
      needsRepo: true,
      enter: () => (app.popover = 'repo'),
    },
    { target: [MODAL], title: 'tour.w4.title', body: () => t('tour.w4.body'), needsRepo: true, enter: () => app.openNewWorktree() },
    { target: ['[data-tour="wt-bar"]'], title: 'tour.w5.title', body: () => t('tour.w5.body') },
    {
      target: ['[data-tour="branch-wt"]', '[data-tour="branch-menu"]'],
      title: 'tour.w6.title',
      body: () => t('tour.w6.body'),
      needsRepo: true,
      enter: () => (app.popover = 'branch'),
    },
    { target: [MODAL], title: 'tour.w7.title', body: () => t('tour.w7.body'), needsRepo: true, enter: () => app.openWorktrees() },
  ],
};

const shortcuts: TourDef = {
  id: 'shortcuts',
  icon: 'keyboard',
  name: 'tour.keys.name',
  desc: 'tour.keys.desc',
  steps: [st('k1', { target: ['[data-tour="palette"]'], enter: () => (app.paletteOpen = true) }), st('k2'), st('k3'), st('k4')],
};

const appearance: TourDef = {
  id: 'appearance',
  icon: 'palette',
  name: 'tour.look.name',
  desc: 'tour.look.desc',
  steps: [
    st('a1', { target: [MODAL], enter: () => app.openSettings('appearance') }),
    st('a2', { target: [MODAL], enter: () => app.openSettings('themes') }),
    st('a3', { target: [MODAL], enter: () => app.openSettings('general') }),
    st('a4'),
  ],
};

const pointer: TourDef = { id: 'pointer', icon: 'help', name: 'tour.guides', desc: 'tour.guides', steps: [pointerStep] };

/** Tours listed in Settings, the "?" menu and the command palette. */
export const TOURS: TourDef[] = [basics, changes, diff, branches, historyTour, blame, stash, patch, worktree, shortcuts, appearance];
const ALL: TourDef[] = [...TOURS, pointer];

class TourState {
  active: TourDef | null = $state(null);
  index = $state(0);
  /** Bumped on every step change so delayed step setup can tell it is stale. */
  seq = 0;
  private prevTab: 'changes' | 'history' = 'changes';

  get step(): TourStep | null {
    return this.active?.steps[this.index] ?? null;
  }

  /** Listed tours the user has not finished or skipped yet. */
  get unseen(): TourDef[] {
    return TOURS.filter((d) => !app.config.toursSeen.includes(d.id));
  }

  /** Whether the "?" button shows a dot: a tour is unseen and its badge has not been noticed. */
  get hasNews(): boolean {
    return this.unseen.some((d) => !app.config.toursNoticed.includes(d.id));
  }

  start(id: TourId) {
    const def = ALL.find((d) => d.id === id);
    if (!def) return;
    if (!this.active) this.prevTab = app.tab;
    this.active = def;
    this.go(0);
  }

  go(i: number) {
    const def = this.active;
    if (!def || i < 0 || i >= def.steps.length) return;
    this.index = i;
    this.seq++;
    this.clearUi();
    const step = def.steps[i];
    if (step.enter && (!step.needsRepo || app.repo)) step.enter();
  }

  next() {
    if (!this.active) return;
    if (this.index < this.active.steps.length - 1) this.go(this.index + 1);
    else this.finish();
  }

  back() {
    this.go(this.index - 1);
  }

  /** Leaving early still shows where tours live, so the user can come back later. */
  skip() {
    const def = this.active;
    if (!def) return;
    const last = def.steps.length - 1;
    this.markSeen(def.id);
    if (this.index >= last || def.id === 'pointer') this.end();
    else if (def.steps[last].target === HELP) this.go(last);
    else this.start('pointer');
  }

  finish() {
    if (this.active) this.markSeen(this.active.id);
    this.end();
  }

  private clearUi() {
    app.popover = null;
    app.dialog = null;
    app.menu = null;
    app.blame = null;
    app.paletteOpen = false;
  }

  private end() {
    this.active = null;
    this.index = 0;
    this.seq++;
    this.clearUi();
    if (app.repo) app.tab = this.prevTab;
  }

  private markSeen(id: TourId) {
    if (id === 'pointer' || app.config.toursSeen.includes(id)) return;
    app.config.toursSeen = [...app.config.toursSeen, id];
  }

  noticeAll() {
    const ids = TOURS.map((d) => d.id).filter((id) => !app.config.toursNoticed.includes(id));
    if (ids.length) app.config.toursNoticed = [...app.config.toursNoticed, ...ids];
  }

  reset() {
    app.config.toursSeen = [];
    app.config.toursNoticed = [];
  }
}

export const tour = new TourState();
