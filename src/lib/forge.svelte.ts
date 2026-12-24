// Merge / pull request state for the open repository: which server it lives on, the open MR of
// the current branch, the target branch, and when the toolbar button is enabled.
import {
  api,
  type ForgeProject,
  type ForgeRemote,
  type ForgeTarget,
  type ForgeUser,
  type MrInfo,
  type TargetInfo,
} from './api';
import { app, type SavedReviewer } from './state.svelte';
import { t } from './i18n';

export const TOKEN_INVALID = 'TOKEN_INVALID:';
export const MISSING_SCOPE = 'MISSING_SCOPE:';

/** Strips the backend's error markers for display. */
export function errText(e: unknown): string {
  return String(e).replace(TOKEN_INVALID, '').replace(MISSING_SCOPE, '').trim();
}

export function isSupported(kind: string | undefined): kind is 'gitlab' | 'github' {
  return kind === 'gitlab' || kind === 'github';
}

export function targetOf(r: { kind: string; host: string; scheme: string; project?: string }): ForgeTarget {
  return { kind: r.kind, host: r.host, scheme: r.scheme, project: r.project ?? '' };
}

/** Page where the user creates a token, with name and scope pre-filled where the server allows. */
export function tokenPageUrl(kind: string, host: string, scheme: string): string {
  if (kind === 'github') {
    const web = host === 'github.com' ? 'https://github.com' : `${scheme}://${host}`;
    return `${web}/settings/tokens/new?description=RGit&scopes=repo`;
  }
  return `${scheme}://${host}/-/user_settings/personal_access_tokens?name=RGit&scopes=api`;
}

/** "merge request" on GitLab, "pull request" elsewhere. */
export function mrWord(kind: string | undefined): { create: string; short: string; prefix: string } {
  return kind === 'gitlab'
    ? { create: t('mr.createMr'), short: 'MR', prefix: '!' }
    : { create: t('mr.createPr'), short: 'PR', prefix: '#' };
}

export interface ButtonState {
  hidden: boolean;
  disabled: boolean;
  /** Existing open MR: the button opens it. */
  open: MrInfo | null;
  label: string;
  sub: string;
  tip: string;
}

const MEMBERS_TTL = 24 * 3600 * 1000;

interface MemberCache {
  at: number;
  users: ForgeUser[];
}

export function cachedMembers(host: string, project: string): MemberCache | null {
  try {
    const raw = localStorage.getItem(`rgit.members:${host}/${project}`);
    return raw ? (JSON.parse(raw) as MemberCache) : null;
  } catch {
    return null;
  }
}

export function storeMembers(host: string, project: string, users: ForgeUser[]) {
  try {
    localStorage.setItem(`rgit.members:${host}/${project}`, JSON.stringify({ at: Date.now(), users } satisfies MemberCache));
  } catch {
    // Storage full or disabled: the list is simply loaded again next time.
  }
}

export function membersFresh(c: MemberCache | null): boolean {
  return !!c && Date.now() - c.at < MEMBERS_TTL;
}

const RECHECK_MS = 24 * 3600 * 1000;

/** Looks a person up (email or @username) and checks their access to `target.project`. */
export async function checkReviewer(target: ForgeTarget, query: string): Promise<SavedReviewer> {
  const res = await api.forgeCheckReviewer(target, query);
  return { query: query.trim(), user: res.user, status: res.status, project: target.project, checkedAt: Date.now() };
}

/** Re-checks saved reviewers of `host` against `target.project` when stale or checked for another project. */
export async function recheckSaved(host: string, target: ForgeTarget, force = false) {
  const list = app.config.savedReviewers[host] ?? [];
  for (const entry of list) {
    if (!force && entry.project === target.project && Date.now() - entry.checkedAt < RECHECK_MS) continue;
    try {
      const fresh = await checkReviewer(target, entry.query);
      const cur = app.config.savedReviewers[host] ?? [];
      app.config.savedReviewers = { ...app.config.savedReviewers, [host]: cur.map((e) => (e.query === entry.query ? fresh : e)) };
    } catch (e) {
      if (String(e).includes(TOKEN_INVALID)) return;
    }
  }
}

class ForgeState {
  remote: ForgeRemote | null = $state(null);
  project: ForgeProject | null = $state(null);
  openMr: MrInfo | null = $state(null);
  /** The saved token was rejected; the popup starts at Step 1. */
  tokenInvalid = $state(false);
  targetBranch: string | null = $state(null);
  target: TargetInfo | null = $state(null);
  /** Repository path the state above belongs to. */
  private forPath: string | null = null;
  private projectCache = new Map<string, ForgeProject>();
  private seq = 0;

  get forgeTarget(): ForgeTarget | null {
    return this.remote && isSupported(this.remote.kind) ? targetOf(this.remote) : null;
  }

  reset() {
    this.remote = null;
    this.project = null;
    this.openMr = null;
    this.target = null;
    this.targetBranch = null;
    this.tokenInvalid = false;
    this.forPath = null;
  }

  private onlineSeq = 0;

  /** Re-reads the remote and the target comparison. `online` also asks the server (project, open MR). */
  async refresh(online: boolean) {
    const path = app.path;
    if (!path) return this.reset();
    if (this.forPath !== path) {
      this.reset();
      this.forPath = path;
      online = true;
    }
    const seq = ++this.seq;
    let remote: ForgeRemote | null = null;
    try {
      remote = await api.forgeDetect(path, app.config.forgeHosts);
    } catch {
      remote = null;
    }
    if (seq !== this.seq || app.path !== path) return;
    this.remote = remote;
    if (online) this.refreshOnline(path, remote);
    await this.refreshTarget(seq);
  }

  /** Project info and the branch's open MR. Has its own sequence so local refreshes don't drop it. */
  private async refreshOnline(path: string, remote: ForgeRemote | null) {
    const seq = ++this.onlineSeq;
    const branch = app.status?.branch ?? null;
    if (!remote || !isSupported(remote.kind) || !remote.hasToken) {
      this.openMr = null;
      return;
    }
    const ft = targetOf(remote);
    const key = `${remote.host}/${remote.project}`;
    try {
      let project = this.projectCache.get(key) ?? null;
      if (!project) {
        project = await api.forgeProject(ft);
        this.projectCache.set(key, project);
      }
      const mr = branch ? await api.forgeOpenMr(ft, branch) : null;
      if (seq !== this.onlineSeq || app.path !== path) return;
      const defaultChanged = this.project?.defaultBranch !== project.defaultBranch;
      this.project = project;
      this.openMr = mr;
      this.tokenInvalid = false;
      if (defaultChanged) await this.refreshTarget();
    } catch (e) {
      if (seq !== this.onlineSeq) return;
      // Offline or server error: keep what we had; a rejected token is fixed in the popup.
      if (String(e).includes(TOKEN_INVALID)) this.tokenInvalid = true;
    }
  }

  /** Default target: last one used for this repo, else the project's default branch, else origin/HEAD. */
  private async refreshTarget(seq = this.seq) {
    const path = app.path;
    const remote = this.remote;
    if (!path || !remote || !remote.remote) {
      this.target = null;
      this.targetBranch = null;
      return;
    }
    try {
      let branch: string | null = app.config.mrTargets[path] ?? this.project?.defaultBranch ?? null;
      let info = await api.targetInfo(path, remote.remote, branch);
      if (!branch) {
        branch =
          info.remoteHead ??
          ['main', 'master', 'develop'].find((b) => app.branches.some((x) => x.remote && x.name === `${remote.remote}/${b}`)) ??
          null;
        if (branch) info = await api.targetInfo(path, remote.remote, branch);
      }
      if (seq !== this.seq) return;
      this.targetBranch = branch;
      this.target = info;
    } catch {
      if (seq === this.seq) this.target = null;
    }
  }

  get button(): ButtonState {
    const st = app.status;
    const r = this.remote;
    const w = mrWord(r?.kind);
    const base = { hidden: false, disabled: true, open: null, label: w.create, sub: '', tip: '' };
    if (!app.repo || !st) return { ...base, hidden: true };
    if (!r) return { ...base, sub: t('mr.state.noRemote'), tip: t('mr.tip.noRemote') };
    if (r.kind === 'unsupported' || r.kind === 'bitbucket')
      return { ...base, sub: t('mr.state.unsupported'), tip: r.kind === 'bitbucket' ? t('mr.tip.bitbucket') : t('mr.tip.unsupported') };
    if (st.detached || st.unborn || !st.branch) return { ...base, sub: t('mr.state.noBranch'), tip: t('mr.tip.noBranch') };
    if (st.state !== 'clean' || st.files.some((f) => f.kind === 'conflicted'))
      return { ...base, sub: t('mr.state.inProgress', { state: st.state }), tip: t('mr.tip.inProgress', { state: st.state }) };
    if (this.openMr) {
      const label = `${w.short} ${w.prefix}${this.openMr.number} · ${t('mr.open')}`;
      return { ...base, disabled: false, open: this.openMr, label, sub: `→ ${this.openMr.targetBranch}`, tip: this.openMr.title };
    }
    if (app.busy) return { ...base, sub: t('mr.state.busy'), tip: t('mr.state.busy') };
    const target = this.targetBranch;
    if (target && this.target?.targetExists && this.target.ahead === 0)
      return { ...base, sub: t('mr.state.nothing'), tip: t('mr.tip.nothing', { branch: st.branch, target }) };
    let sub = target ? `${st.branch} → ${target}` : st.branch;
    if (!st.upstream) sub = t('mr.state.notPushed');
    else if (st.ahead > 0) sub = t('mr.state.unpushed', { n: st.ahead });
    else if (r.kind === 'unknown') sub = r.host;
    return { ...base, disabled: false, sub, tip: `${w.create} · Ctrl+M` };
  }

  /** Opens the popup, or the existing MR in the browser. `force` opens the popup even when the button is disabled for "nothing to merge". */
  activate(force = false) {
    const b = this.button;
    if (b.hidden) return;
    if (b.open && !force) {
      api.openUrl(b.open.url).catch((e) => app.error(e));
      return;
    }
    const nothingOnly = b.disabled && b.sub === t('mr.state.nothing');
    if (b.disabled && !(force && nothingOnly)) {
      if (b.tip) app.toast(b.tip);
      return;
    }
    app.popover = null;
    app.dialogArg = null;
    app.dialog = 'mergeRequest';
  }
}

export const forge = new ForgeState();
