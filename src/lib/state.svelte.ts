import { listen } from '@tauri-apps/api/event';
import { DEFAULT_EVENTS, defaultMrWatch, type MrWatchConfig } from './mrwatch-config';
import { SvelteSet } from 'svelte/reactivity';
import {
  api,
  type BranchInfo,
  type CommitInfo,
  type MergeMode,
  type DiffLine,
  type FileChange,
  type ForgeUser,
  type Progress,
  type PullMode,
  type ReviewerStatus,
  type RepoInfo,
  type RepoStatus,
  type TagInfo,
  type TerminalInfo,
  type WorktreeInfo,
  type WorktreeMode,
} from './api';
import { t, type Lang } from './i18n';
import { PRESETS, type Theme } from './themes';

export type ChangesFilter = 'all' | 'new' | 'modified' | 'deleted';

export interface Config {  repos: RepoInfo[];
  current: string | null;
  theme: string;
  customThemes: Theme[];
  followSystem: boolean;
  lightTheme: string;
  darkTheme: string;
  lang: Lang;
  editor: string;
  /** "auto", "custom" or a TerminalInfo id. */
  terminal: string;
  /** Command for the "custom" terminal; {path} is replaced with the quoted folder. */
  terminalCommand: string;
  autoCheckUpdates: boolean;
  /** Commit message saved before an update restarts the app; restored once. */
  pendingDraft: { path: string; summary: string; description: string } | null;
  autoFetchMinutes: number;
  diffMode: 'unified' | 'split';
  ignoreWs: boolean;
  historyMode: 'list' | 'graph';
  sidebarWidth: number;
  /** Width of the changed-files column in commit details. */
  commitFilesWidth: number;
  /** Blame with -w -M -C -C so moved or re-indented lines keep their original author. */
  blameDetectMoves: boolean;
  /** Stored file name of the background image, or null. */
  background: string | null;
  /** Opacity of the panels drawn over the background image, 0.2..1. */
  panelOpacity: number;
  bgBlur: number;
  /** Linked worktrees whose "you are in a worktree" bar was closed. */
  worktreeBarHidden: string[];
  /** The first-launch welcome (with its tour offer) was answered. */
  welcomeDone: boolean;
  /** Guided tours finished or skipped. */
  toursSeen: string[];
  /** Tours whose "new" dot on the help button was already noticed. */
  toursNoticed: string[];
  /** Default for Pull: "rebase" replays unpushed commits on top (no merge commit). */
  pullStrategy: PullMode;
  /** Set uncommitted changes aside during pull/sync and restore them afterwards. */
  autostash: boolean;
  /** Show the incoming/outgoing commits before syncing. */
  syncPreview: boolean;
  /** Provider chosen by the user for self-hosted servers: host → "gitlab" | "github". */
  forgeHosts: Record<string, string>;
  /** Connected accounts (the token itself is in the system keychain): host → who. */
  forgeAccounts: Record<string, ForgeAccountInfo>;
  /** Last merge request target per repository path. */
  mrTargets: Record<string, string>;
  /** People often asked for review, per server host. */
  savedReviewers: Record<string, SavedReviewer[]>;
  mrOpenAfterCreate: boolean;
  mrDeleteSource: boolean;
  mrSquash: boolean;
  /** Last choice in the Merge popup. */
  mergeMode: MergeMode;
  /** Checking my merge requests for news. */
  mrWatch: MrWatchConfig;
}

export interface ForgeAccountInfo {
  kind: string;
  scheme: string;
  username: string;
  name: string | null;
  expiresAt: string | null;
}

export interface SavedReviewer {
  /** What the user typed: an email or @username. */
  query: string;
  user: ForgeUser | null;
  status: ReviewerStatus;
  /** Project the access status was checked against. */
  project: string;
  checkedAt: number;
}

export interface SyncArg {
  push: boolean;
}

/** git's wording when a push is refused because the remote has commits we don't. */
/** Cherry-pick (commits from another branch) or revert (one commit of this branch). */
export interface PickArg {
  mode: 'cherry-pick' | 'revert';
  commits: CommitInfo[];
}

export interface MergeArg {
  branch: string | null;
}

/** Edit the commits after `base` (null = from the first commit). */
export interface EditCommitsArg {
  base: string | null;
  baseLabel: string;
}

export interface RebaseOntoArg {
  onto: string | null;
}

export function isPushRejected(err: string): boolean {
  return /\[rejected\]|\(fetch first\)|non-fast-forward|Updates were rejected/i.test(err);
}

export function defaultConfig(): Config {
  return {
    repos: [],
    current: null,
    theme: 'github-dark',
    customThemes: [],
    followSystem: false,
    lightTheme: 'github-light',
    darkTheme: 'github-dark',
    lang: navigator.language.toLowerCase().startsWith('vi') ? 'vi' : 'en',
    editor: 'code',
    terminal: 'auto',
    terminalCommand: '',
    autoCheckUpdates: true,
    pendingDraft: null,
    autoFetchMinutes: 5,
    diffMode: 'unified',
    ignoreWs: false,
    historyMode: 'list',
    sidebarWidth: 320,
    commitFilesWidth: 260,
    blameDetectMoves: true,
    background: null,
    panelOpacity: 0.82,
    bgBlur: 0,
    worktreeBarHidden: [],
    welcomeDone: false,
    toursSeen: [],
    toursNoticed: [],
    pullStrategy: 'rebase',
    autostash: true,
    syncPreview: true,
    forgeHosts: {},
    forgeAccounts: {},
    mrTargets: {},
    savedReviewers: {},
    mrOpenAfterCreate: true,
    mrDeleteSource: true,
    mrSquash: false,
    mergeMode: 'no-ff',
    mrWatch: defaultMrWatch(),
  };
}

export interface MenuItem {
  label?: string;
  action?: () => unknown;
  danger?: boolean;
  disabled?: boolean;
  separator?: boolean;
  children?: MenuItem[];
}

interface Toast {
  id: number;
  kind: 'error' | 'info' | 'success';
  text: string;
  action?: { label: string; run: () => void };
}

interface ConfirmState {
  message: string;
  danger: boolean;
  okLabel?: string;
  resolve: (ok: boolean) => void;
}

interface PromptState {
  title: string;
  value: string;
  placeholder?: string;
  transform?: (v: string) => string;
  finalize?: (v: string) => string;
  resolve: (v: string | null) => void;
}

export type Dialog =
  | 'addRepo'
  | 'createBranch'
  | 'settings'
  | 'stashes'
  | 'newWorktree'
  | 'worktrees'
  | 'removeWorktree'
  | 'pruneWorktrees'
  | 'branchInWorktree'
  | 'applyPatch'
  | 'sync'
  | 'mergeRequest'
  | 'rebaseOnto'
  | 'pick'
  | 'merge'
  | 'editCommits'
  | null;

export interface ApplyPatchArg {
  files: string[];
}

export interface NewWorktreeArg {
  mode: WorktreeMode;
  target: string;
}

export interface RemoveWorktreeArg {
  repo: string;
  wt: WorktreeInfo;
  /** Reopen the Worktrees dialog afterwards. */
  back: boolean;
}

export interface PruneWorktreesArg {
  repo: string;
  back: boolean;
}

export interface BranchInWorktreeArg {
  branch: string;
  wt: WorktreeInfo;
}

export function samePath(a: string, b: string): boolean {
  const win = a.includes('\\') || /^[a-z]:/i.test(a);
  return win ? a.toLowerCase() === b.toLowerCase() : a === b;
}

let toastId = 0;

/** Splits a commit message into its first line and the rest. */
function splitMessage(msg: string) {
  const [summary, ...rest] = msg.trim().split('\n');
  return { summary: summary.trim(), description: rest.join('\n').trim() };
}

class AppState {
  ready = $state(false);
  /** Set when the saved config could not be read; saving is disabled so it is not overwritten. */
  configLocked = $state(false);
  bgUrl: string | null = $state(null);
  config: Config = $state(defaultConfig());
  gitVersion = $state('');
  terminals: TerminalInfo[] = $state([]);
  activeTheme: Theme = $state(PRESETS[0]);

  repo: RepoInfo | null = $state(null);
  status: RepoStatus | null = $state(null);
  branches: BranchInfo[] = $state([]);
  tags: TagInfo[] = $state([]);
  /** Worktrees of the open repository (main first), without change counts. */
  worktrees: WorktreeInfo[] = $state([]);

  tab: 'changes' | 'history' = $state('changes');
  changesFilter: ChangesFilter = $state('all');
  changesQuery = $state('');
  selectedFile: string | null = $state(null);
  /** Whether the selected file is the one in the staged list. */
  selectedStaged = $state(false);
  historyVersion = $state(0);
  historyFilter = $state('');

  busy: string | null = $state(null);
  /** Repository whose last push was rejected because the remote has new commits. */
  pushRejected: string | null = $state(null);
  progress = $state('');
  lastFetched: Record<string, number> = $state({});
  lastCommit: { summary: string; time: number } | null = $state(null);

  draft = $state({ summary: '', description: '', amend: false });
  /** What was typed before "amend" replaced it with the last commit's message. */
  beforeAmend = { summary: '', description: '' };

  toasts: Toast[] = $state([]);
  menu: { x: number; y: number; items: MenuItem[] } | null = $state(null);
  popover: 'repo' | 'branch' | 'help' | 'mrs' | null = $state(null);
  dialog: Dialog = $state(null);
  dialogArg: unknown = $state(null);
  confirmState: ConfirmState | null = $state(null);
  promptState: PromptState | null = $state(null);
  paletteOpen = $state(false);
  /** File being blamed; `rev` null means the working tree. */
  blame: { file: string; rev: string | null } | null = $state(null);

  get path(): string | null {
    return this.repo?.path ?? null;
  }

  get files(): FileChange[] {
    return this.status?.files ?? [];
  }

  /** Main worktree of the open repository (the repository itself when it is not a linked worktree). */
  get mainPath(): string | null {
    return this.repo ? (this.repo.mainPath ?? this.repo.path) : null;
  }

  /** The other worktree that has `branch` checked out, if any. */
  worktreeOf(branch: string): WorktreeInfo | undefined {
    return this.worktrees.find((w) => !w.current && w.branch === branch);
  }

  get remoteName(): string {
    return this.status?.upstream?.split('/')[0] ?? 'origin';
  }

  async loadBackground(name: string) {
    try {
      this.bgUrl = (await api.backgroundLoad(name)) ?? null;
    } catch (e) {
      this.bgUrl = null;
      this.error(e);
    }
  }

  async setBackground(src: string) {
    try {
      const name = await api.backgroundSet(src);
      this.config.background = name;
      await this.loadBackground(name);
    } catch (e) {
      this.error(e);
    }
  }

  async clearBackground() {
    this.config.background = null;
    this.bgUrl = null;
    await api.backgroundClear().catch((e) => this.error(e));
  }

  async init() {
    try {
      this.gitVersion = await api.gitVersion();
    } catch {
      this.gitVersion = '';
    }
    api.terminals().then((list) => (this.terminals = list), () => {});
    try {
      const saved = (await api.configLoad()) as Partial<Config> | null;
      if (saved && typeof saved === 'object') this.config = { ...defaultConfig(), ...saved };
      const w = this.config.mrWatch;
      this.config.mrWatch = { ...defaultMrWatch(), ...w, events: { ...DEFAULT_EVENTS, ...w?.events } };
    } catch (e) {
      this.configLocked = true;
      this.error(e);
    }
    if (this.config.background) this.loadBackground(this.config.background);
    await listen<Progress>('git-progress', (e) => {
      if (e.payload.op === 'clone' || e.payload.path === this.path) this.progress = e.payload.line;
    });
    this.ready = true;
    if (this.config.current) {
      try {
        await this.openRepo(this.config.current);
      } catch {
        this.config.current = null;
      }
    }
    const draft = this.config.pendingDraft;
    if (draft) {
      this.config.pendingDraft = null;
      if (draft.path === this.path) this.draft = { summary: draft.summary, description: draft.description, amend: false };
    }
  }

  // ---------- feedback ----------

  toast(text: string, kind: Toast['kind'] = 'info', ms = 4000, action?: Toast['action']) {
    const id = ++toastId;
    this.toasts.push({ id, kind, text, action });
    if (ms > 0) setTimeout(() => this.dismiss(id), ms);
  }

  dismiss(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  error(e: unknown) {
    this.toast(String(e), 'error', 9000);
  }

  confirm(message: string, opts: { danger?: boolean; okLabel?: string } = {}): Promise<boolean> {
    return new Promise((resolve) => {
      this.confirmState = { message, danger: !!opts.danger, okLabel: opts.okLabel, resolve };
    });
  }

  prompt(
    title: string,
    opts: { value?: string; placeholder?: string; transform?: (v: string) => string; finalize?: (v: string) => string } = {},
  ): Promise<string | null> {
    return new Promise((resolve) => {
      this.promptState = { title, value: opts.value ?? '', placeholder: opts.placeholder, transform: opts.transform, finalize: opts.finalize, resolve };
    });
  }

  openMenu(e: MouseEvent, items: MenuItem[]) {
    e.preventDefault();
    e.stopPropagation();
    this.menu = { x: e.clientX, y: e.clientY, items };
  }

  /** Runs a git operation with a busy indicator; errors become toasts. Returns false on failure. */
  async run(label: string, fn: () => Promise<unknown>, opts: { silent?: boolean } = {}): Promise<boolean> {
    if (this.busy && !opts.silent) return false;
    if (!opts.silent) this.busy = label;
    try {
      await fn();
      return true;
    } catch (e) {
      if (!opts.silent) this.error(e);
      return false;
    } finally {
      if (!opts.silent) {
        this.busy = null;
        this.progress = '';
      }
    }
  }

  // ---------- repository ----------

  async openRepo(path: string) {
    const info = await api.repoOpen(path);
    // Linked worktrees are listed under their main repository instead of on their own.
    const listed = info.mainPath ?? info.path;
    if (!this.config.repos.some((r) => samePath(r.path, listed) || samePath(r.path, info.path))) {
      const main = info.mainPath ? await api.repoOpen(info.mainPath).catch(() => null) : info;
      if (main) {
        this.config.repos = [...this.config.repos, { path: main.path, name: main.name }].sort((a, b) => a.name.localeCompare(b.name));
      }
    }
    this.config.current = info.path;
    if (this.repo?.path !== info.path) {
      this.repo = info;
      this.worktrees = [];
      this.status = null;
      this.changesFilter = 'all';
      this.changesQuery = '';
      this.selectedFile = null;
      this.historyFilter = '';
      this.lastCommit = null;
      this.draft = { summary: '', description: '', amend: false };
    }
    await this.refreshAll();
  }

  removeRepo(path: string) {
    this.config.repos = this.config.repos.filter((r) => r.path !== path);
    if (this.config.current === path) {
      this.config.current = null;
      this.repo = null;
      this.status = null;
      const next = this.config.repos[0];
      if (next) this.openRepo(next.path).catch((e) => this.error(e));
    }
  }

  async refreshStatus() {
    const path = this.path;
    if (!path) return;
    const st = await api.status(path);
    if (path !== this.path) return;
    // Keep the selection on the same file; when it moved to the other area (staged or unstaged
    // as a whole), follow it there.
    const sel = this.selectedFile;
    const inArea = (staged: boolean) => !!sel && (staged ? st.staged : st.unstaged).some((f) => f.path === sel);
    if (!inArea(this.selectedStaged)) {
      if (inArea(!this.selectedStaged)) this.selectedStaged = !this.selectedStaged;
      else if (st.unstaged.length) this.select(st.unstaged[0].path, false);
      else if (st.staged.length) this.select(st.staged[0].path, true);
      else this.selectedFile = null;
    }
    const prev = this.status;
    if (JSON.stringify(st) !== JSON.stringify(prev)) this.status = st;
    // HEAD moved outside RGit (terminal commit, checkout…): history and refs are stale.
    if (prev && (prev.headId !== st.headId || prev.branch !== st.branch)) {
      // The message on screen belongs to the old HEAD; never amend another commit with it.
      if (this.draft.amend) this.setAmend(false);
      this.historyVersion++;
      this.refreshRefs().catch(() => {});
    }
  }

  async refreshRefs() {
    const path = this.path;
    if (!path) return;
    const [b, t, w] = await Promise.all([api.branches(path), api.tags(path), api.worktreeList(path, false).catch(() => [])]);
    if (path !== this.path) return;
    this.branches = b;
    this.tags = t;
    this.worktrees = w;
  }

  async refreshWorktrees() {
    const path = this.path;
    if (!path) return;
    const w = await api.worktreeList(path, false).catch(() => null);
    if (w && path === this.path) this.worktrees = w;
  }

  async refreshAll() {
    try {
      await Promise.all([this.refreshStatus(), this.refreshRefs()]);
      this.historyVersion++;
    } catch (e) {
      this.error(e);
    }
  }

  // ---------- sync ----------

  async fetch(silent = false) {
    const path = this.path;
    if (!path) return;
    const ok = await this.run('fetch', () => api.fetch(path), { silent });
    if (ok) this.lastFetched[path] = Date.now();
    await this.refreshAll();
  }

  /** Like `run`, but hands the error back instead of showing it. "busy" when another operation runs. */
  private async attempt(label: string, fn: () => Promise<unknown>): Promise<string | null> {
    if (this.busy) return 'busy';
    this.busy = label;
    try {
      await fn();
      return null;
    } catch (e) {
      return String(e);
    } finally {
      this.busy = null;
      this.progress = '';
    }
  }

  async pull(mode: PullMode = this.config.pullStrategy): Promise<boolean> {
    const path = this.path;
    if (!path) return false;
    const err = await this.attempt('pull', () => api.pull(path, mode, this.config.autostash));
    if (!err) {
      this.lastFetched[path] = Date.now();
      this.pushRejected = null;
    }
    await this.refreshAll();
    if (err && err !== 'busy') {
      // Stopped on a conflict: the conflict banner takes over (Abort / Continue).
      if (this.status && this.status.state !== 'clean') this.toast(t('sync.conflicts'), 'error', 9000);
      else this.error(err);
    }
    return !err;
  }

  /** `force` = --force-with-lease, for a branch whose pushed commits were rewritten by a rebase. */
  async push(force = false): Promise<boolean> {
    const path = this.path;
    if (!path) return false;
    const err = await this.attempt('push', () => api.push(path, force));
    if (!err) this.pushRejected = null;
    else if (isPushRejected(err)) this.pushRejected = path;
    else if (err !== 'busy') this.error(err);
    await this.refreshAll();
    return !err;
  }

  /** Fetch, then pull (rebase) and push. Shows the preview first when that setting is on. */
  async sync(push = true) {
    if (!this.path || this.busy) return;
    await this.fetch();
    if (this.config.syncPreview) {
      this.dialogArg = { push } satisfies SyncArg;
      this.dialog = 'sync';
      return;
    }
    await this.runSync(push);
  }

  openPick(mode: PickArg['mode'], commits: CommitInfo[]) {
    if (!commits.length || !this.status || this.status.state !== 'clean') return;
    this.dialogArg = { mode, commits } satisfies PickArg;
    this.dialog = 'pick';
  }

  openMerge(branch: string | null = null) {
    if (!this.status?.branch || this.status.state !== 'clean') return;
    this.dialogArg = { branch } satisfies MergeArg;
    this.dialog = 'merge';
  }

  openEditCommits(base: string | null, baseLabel: string) {
    if (!this.status?.branch || this.status.state !== 'clean') return;
    this.dialogArg = { base, baseLabel } satisfies EditCommitsArg;
    this.dialog = 'editCommits';
  }

  /**
   * Runs an operation that moves HEAD, then shows `done` with an Undo button that puts the
   * branch back where it was (reset --keep: uncommitted changes are kept, never thrown away).
   * Returns false when it failed or stopped on a conflict (the conflict banner takes over).
   */
  async rewrite(label: string, fn: () => Promise<unknown>, done: string): Promise<boolean> {
    const path = this.path;
    const before = this.status?.headId;
    if (!path || !before) return false;
    const err = await this.attempt(label, fn);
    await this.refreshAll();
    if (err === 'busy') return false;
    if (err) {
      if (this.status && (this.status.state !== 'clean' || this.files.some((f) => f.kind === 'conflicted'))) {
        this.toast(t('rewrite.paused'), 'error', 9000);
      } else this.error(err);
      return false;
    }
    const after = this.status?.headId;
    if (after && after !== before) {
      this.toast(done, 'success', 12000, { label: t('rewrite.undo'), run: () => this.undoTo(path, before, after) });
    }
    return true;
  }

  private async undoTo(path: string, before: string, after: string) {
    if (this.path !== path || this.status?.headId !== after) {
      this.toast(t('rewrite.undoGone'), 'error', 6000);
      return;
    }
    await this.run('reset', () => api.reset(path, before, 'keep'));
    await this.refreshAll();
  }

  /** Opens "Rebase onto another branch", optionally with the new base already chosen. */
  openRebaseOnto(onto?: string) {
    if (!this.status?.branch) return;
    this.dialogArg = { onto: onto ?? null } satisfies RebaseOntoArg;
    this.dialog = 'rebaseOnto';
  }

  /** Moves the branch's own commits from `from` onto `onto`. False when it failed or stopped on a conflict. */
  async rebaseOnto(onto: string, from: string | null): Promise<boolean> {
    const path = this.path;
    if (!path) return false;
    const err = await this.attempt('rebase', () => api.rebaseOnto(path, onto, from, this.config.autostash));
    await this.refreshAll();
    if (err && err !== 'busy') {
      if (this.status && this.status.state !== 'clean') this.toast(t('onto.conflicts'), 'error', 12000);
      else this.error(err);
    }
    return !err;
  }

  /** Force push (with lease) after confirming. */
  async forcePush() {
    const st = this.status;
    if (!st?.branch || !st.upstream) return;
    if (!(await this.confirm(t('onto.confirmForce', { upstream: st.upstream }), { danger: true, okLabel: t('onto.forcePush') }))) return;
    await this.push(true);
  }

  async runSync(push: boolean) {
    const ok = !this.status?.upstream || this.status.behind === 0 || (await this.pull('rebase'));
    if (!ok || !push) return;
    const st = this.status;
    if (st && st.branch && (!st.upstream || st.ahead > 0)) await this.push();
  }

  // ---------- staging ----------

  /** Paths git needs to (un)stage a file, including the source of a rename. */
  private pathsOf(files: FileChange[]): string[] {
    return files.flatMap((f) => (f.oldPath ? [f.path, f.oldPath] : [f.path]));
  }

  async stage(files: FileChange[]) {
    const path = this.path;
    if (!path || !files.length) return;
    await this.run('stage', () => api.stagePaths(path, this.pathsOf(files)));
    await this.refreshStatus();
  }

  async unstage(files: FileChange[]) {
    const path = this.path;
    if (!path || !files.length) return;
    await this.run('unstage', () => api.unstagePaths(path, this.pathsOf(files)));
    await this.refreshStatus();
  }

  /** Stages (from the unstaged area) or unstages (from the staged area) some changed lines. */
  async stageLines(file: FileChange, staged: boolean, lines: DiffLine[]) {
    const path = this.path;
    if (!path || !lines.length) return;
    const del = lines.filter((l) => l.kind === 'del').map((l) => l.old!);
    const add = lines.filter((l) => l.kind === 'add').map((l) => l.new!);
    await this.run(staged ? 'unstage' : 'stage', () => api.stageLines(path, file.path, staged, del, add));
    await this.refreshStatus();
  }

  select(path: string, staged: boolean) {
    this.selectedFile = path;
    this.selectedStaged = staged;
  }

  // ---------- changes ----------

  /** Turning amend on shows the last commit's message; turning it off brings back what was typed. */
  async setAmend(on: boolean) {
    const path = this.path;
    if (!path || on === this.draft.amend) return;
    if (!on) {
      this.draft = { ...this.beforeAmend, amend: false };
      return;
    }
    this.beforeAmend = { summary: this.draft.summary, description: this.draft.description };
    // Empty until the message arrives, so the old text can't be committed as an amend.
    this.draft = { summary: '', description: '', amend: true };
    const draft = this.draft;
    try {
      const msg = await api.headMessage(path);
      if (this.draft === draft) this.draft = { ...splitMessage(msg), amend: true };
    } catch (e) {
      if (this.draft === draft) this.setAmend(false);
      this.error(e);
    }
  }
  async commit() {
    const path = this.path;
    const st = this.status;
    if (!path || !st) return;
    const { summary, description, amend } = this.draft;
    const message = description.trim() ? `${summary.trim()}\n\n${description.trim()}` : summary.trim();
    const ok = await this.run('commit', () => api.commit(path, message, amend));
    if (ok) {
      this.lastCommit = { summary: summary.trim(), time: Date.now() / 1000 };
      this.draft = { ...(amend ? this.beforeAmend : { summary: '', description: '' }), amend: false };
      this.selectedFile = null;
    }
    await this.refreshAll();
  }
  async undoCommit() {
    const path = this.path;
    const st = this.status;
    if (!path || !st) return;
    if (st.upstream && st.ahead === 0) {
      if (!(await this.confirm(t('commit.undoPushed'), { danger: true }))) return;
    }
    let msg = '';
    const ok = await this.run('undo', async () => {
      msg = await api.undoCommit(path);
    });
    if (ok) {
      this.draft = { ...splitMessage(msg), amend: false };
      this.lastCommit = null;
    }
    await this.refreshAll();
  }

  async discard(files: FileChange[]) {
    const path = this.path;
    if (!path || !files.length) return;
    if (!(await this.confirm(t('changes.confirmDiscard', { n: files.length }), { danger: true }))) return;
    await this.run('discard', () => api.discard(path, files));
    await this.refreshAll();
  }

  /** Throws away unstaged changes only; staged changes are kept. */
  async discardUnstaged(files: FileChange[]) {
    const path = this.path;
    if (!path || !files.length) return;
    if (!(await this.confirm(t('changes.confirmDiscardUnstaged', { n: files.length }), { danger: true }))) return;
    await this.run('discard', () => api.discardWorktree(path, files));
    await this.refreshStatus();
  }

  async ignore(...patterns: string[]) {
    const path = this.path;
    if (!path || !patterns.length) return;
    await this.run('ignore', async () => {
      for (const p of patterns) await api.gitignoreAdd(path, p);
    });
    await this.refreshStatus();
  }

  async stashAll() {
    const path = this.path;
    if (!path) return;
    const msg = await this.prompt(t('changes.stash'), { placeholder: t('stash.message') });
    if (msg === null) return;
    await this.run('stash', () => api.stashOp(path, 'push', 0, msg));
    await this.refreshAll();
  }

  // ---------- branches ----------

  async checkout(name: string, remote: boolean) {
    const path = this.path;
    if (!path) return;
    this.popover = null;
    // Git allows a branch in only one worktree; explain instead of surfacing git's error.
    await this.refreshWorktrees();
    const local = remote ? name.slice(name.indexOf('/') + 1) : name;
    const wt = this.worktreeOf(local);
    if (wt) {
      this.dialogArg = { branch: local, wt } satisfies BranchInWorktreeArg;
      this.dialog = 'branchInWorktree';
      return;
    }
    await this.run('checkout', () => api.checkout(path, name, remote));
    await this.refreshAll();
  }

  // ---------- worktrees ----------

  openNewWorktree(mode: WorktreeMode = 'new', target = '') {
    this.popover = null;
    this.dialogArg = { mode, target } satisfies NewWorktreeArg;
    this.dialog = 'newWorktree';
  }

  openWorktrees() {
    this.popover = null;
    this.dialogArg = null;
    this.dialog = 'worktrees';
  }

  openRemoveWorktree(repo: string, wt: WorktreeInfo, back = false) {
    this.popover = null;
    this.dialogArg = { repo, wt, back } satisfies RemoveWorktreeArg;
    this.dialog = 'removeWorktree';
  }

  openPruneWorktrees(repo: string, back = false) {
    this.popover = null;
    this.dialogArg = { repo, back } satisfies PruneWorktreesArg;
    this.dialog = 'pruneWorktrees';
  }

  async openWorktree(path: string) {
    this.popover = null;
    this.dialog = null;
    try {
      await this.openRepo(path);
    } catch (e) {
      this.error(e);
    }
  }

  async lockWorktree(repo: string, wt: WorktreeInfo, lock: boolean) {
    let reason: string | null = null;
    if (lock) {
      reason = await this.prompt(t('wt.lockTitle', { name: wt.name }), { placeholder: t('wt.lockReason') });
      if (reason === null) return;
    }
    await this.run('worktree', () => api.worktreeLock(repo, wt.path, lock, reason));
    await this.refreshWorktrees();
  }

  async renameBranch(name: string) {
    const path = this.path;
    if (!path) return;
    const { branchifyLive, branchifyFinal } = await import('./utils');
    const next = await this.prompt(t('branch.rename'), { value: name, transform: branchifyLive, finalize: branchifyFinal });
    if (!next || next === name) return;
    await this.run('rename', () => api.branchRename(path, name, next));
    await this.refreshAll();
  }

  async deleteBranch(b: BranchInfo) {
    const path = this.path;
    if (!path) return;
    if (!(await this.confirm(t('branch.confirmDelete', { name: b.name }), { danger: true, okLabel: t('common.delete') }))) return;
    try {
      await api.branchDelete(path, b.name, b.remote, false);
    } catch (e) {
      if (!b.remote && String(e).includes('not fully merged')) {
        if (await this.confirm(t('branch.notMerged', { name: b.name }), { danger: true, okLabel: t('common.delete') })) {
          await this.run('delete', () => api.branchDelete(path, b.name, false, true));
        }
      } else {
        this.error(e);
      }
    }
    await this.refreshAll();
  }

  // ---------- patches ----------

  openApplyPatch(files: string[]) {
    if (!this.repo || !files.length) return;
    this.popover = null;
    this.paletteOpen = false;
    this.dialogArg = { files } satisfies ApplyPatchArg;
    this.dialog = 'applyPatch';
  }

  async pickPatch() {
    if (!this.repo) return;
    const { open } = await import('@tauri-apps/plugin-dialog');
    const picked = await open({
      multiple: true,
      title: t('patch.pick'),
      filters: [
        { name: 'Patch', extensions: ['patch', 'diff'] },
        { name: '*', extensions: ['*'] },
      ],
    });
    if (picked?.length) this.openApplyPatch(picked);
  }

  /** Opens Settings on a tab; without one it opens on the default tab rather than whatever dialogArg was left. */
  openSettings(tab: string | null = null) {
    this.dialogArg = tab;
    this.dialog = 'settings';
  }

  openCreateBranch(start: string | null = null) {
    this.popover = null;
    this.dialogArg = start;
    this.dialog = 'createBranch';
  }

  // ---------- system ----------

  openInEditor(target?: string) {
    const p = target ?? this.path;
    if (p) api.openEditor(this.config.editor, p).catch((e) => this.error(e));
  }

  /** Opens a terminal in `target` (default: the current repository) with `kind` or the configured terminal. */
  openTerminal(target?: string, kind?: string) {
    const p = target ?? this.path;
    if (p) api.openTerminal(p, kind ?? this.config.terminal, this.config.terminalCommand).catch((e) => this.error(e));
  }

  reveal(target?: string) {
    const p = target ?? this.path;
    if (p) api.reveal(p).catch((e) => this.error(e));
  }

  async copy(text: string) {
    await navigator.clipboard.writeText(text);
    this.toast(t('common.copied'), 'success', 1500);
  }
}

export const app = new AppState();
