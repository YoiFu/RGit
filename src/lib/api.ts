import { invoke } from '@tauri-apps/api/core';

export type FileKind = 'added' | 'modified' | 'deleted' | 'renamed' | 'untracked' | 'conflicted';

export interface TerminalInfo {
  id: string;
  name: string;
}

export interface RepoInfo {
  path: string;
  name: string;
  /** Main worktree path when this is a linked worktree. */
  mainPath?: string;
}

export interface WorktreeInfo {
  path: string;
  name: string;
  main: boolean;
  current: boolean;
  head: string | null;
  branch: string | null;
  detached: boolean;
  locked: string | null;
  prunable: boolean;
  missing: boolean;
  changes: number | null;
  ahead: number;
  behind: number;
}

export type WorktreeMode = 'branch' | 'remote' | 'new' | 'detach';

export interface PatchFile {
  path: string;
  oldPath: string | null;
  kind: 'added' | 'deleted' | 'modified' | 'renamed';
  additions: number | null;
  deletions: number | null;
  result: 'ok' | 'applied' | 'merge' | 'conflict' | 'fail';
  message: string | null;
}

export interface PatchCheck {
  files: PatchFile[];
  clean: boolean;
  applied: boolean;
  threeWay: boolean;
  conflicts: number;
  strip: number;
  /** CRLF line endings in the patch were converted to LF. */
  lf: boolean;
  commits: { subject: string; author: string }[];
  warnings: string[];
}

export type PatchApplyMode = 'apply' | 'stage' | '3way' | 'reverse' | 'am';

export interface FileChange {
  path: string;
  oldPath: string | null;
  kind: FileKind;
}

export interface RepoStatus {
  branch: string | null;
  detached: boolean;
  unborn: boolean;
  headId: string | null;
  upstream: string | null;
  ahead: number;
  behind: number;
  hasRemote: boolean;
  state: 'clean' | 'merge' | 'rebase' | 'cherry-pick' | 'revert' | 'other';
  stashCount: number;
  files: FileChange[];
  staged: FileChange[];
  unstaged: FileChange[];
}

export interface DiffLine {
  kind: 'add' | 'del' | 'ctx' | 'eof';
  old: number | null;
  new: number | null;
  text: string;
}

export interface DiffHunk {
  header: string;
  oldStart: number;
  oldLines: number;
  newStart: number;
  newLines: number;
  lines: DiffLine[];
}

export interface FileDiff {
  path: string;
  oldPath: string | null;
  binary: boolean;
  image: boolean;
  oldImage: string | null;
  newImage: string | null;
  truncated: boolean;
  hunks: DiffHunk[];
}

export interface Prediction {
  status: 'clean' | 'conflicts' | 'unknown' | 'nothing';
  files: string[];
  commits: number;
  fastForward: boolean;
}

export type MergeMode = 'no-ff' | 'ff' | 'squash';
export type EditAction = 'pick' | 'reword' | 'squash' | 'fixup' | 'drop';

export interface EditStep {
  action: EditAction;
  id: string;
  message: string | null;
}

export interface MrText {
  title: string;
  description: string;
}

export interface CommitInfo {
  id: string;
  shortId: string;
  parents: string[];
  author: string;
  email: string;
  time: number;
  summary: string;
  body: string;
  refs: string[];
}

export type PullMode = 'rebase' | 'merge' | 'ff-only' | 'config';

export interface TargetInfo {
  remoteHead: string | null;
  targetExists: boolean;
  ahead: number | null;
  files: number | null;
  insertions: number | null;
  deletions: number | null;
}

/** "gitlab" | "github" | "bitbucket" | "unsupported" | "unknown" (self-hosted, type not chosen yet). */
export type ForgeKind = 'gitlab' | 'github' | 'bitbucket' | 'unsupported' | 'unknown';

export interface ForgeRemote {
  remote: string;
  url: string;
  host: string;
  scheme: string;
  project: string;
  kind: ForgeKind;
  webUrl: string;
  hasToken: boolean;
}

export interface ForgeTarget {
  kind: string;
  host: string;
  scheme: string;
  project: string;
}

export interface ForgeUser {
  id: string;
  username: string;
  name: string | null;
  avatarUrl: string | null;
}

export interface ForgeAccount {
  user: ForgeUser;
  scopes: string[] | null;
  expiresAt: string | null;
}

export interface ForgeProject {
  defaultBranch: string | null;
  webUrl: string | null;
}

export interface MembersPage {
  users: ForgeUser[];
  nextPage: number | null;
  total: number | null;
}

export interface MrInfo {
  number: number;
  url: string;
  title: string;
  targetBranch: string;
  draft: boolean;
}

export interface CreateMrRequest {
  source: string;
  target: string;
  title: string;
  description: string;
  draft: boolean;
  assignees: ForgeUser[];
  reviewers: ForgeUser[];
  removeSource: boolean;
  squash: boolean;
}

export interface MrCreated {
  mr: MrInfo;
  warnings: string[];
}

export type ReviewerStatus = 'member' | 'no_access' | 'unknown' | 'not_found';

export interface ReviewerCheck {
  status: ReviewerStatus;
  user: ForgeUser | null;
}

export interface LogQuery {
  scope?: 'head' | 'all';
  refs?: string[];
  text?: string;
  author?: string;
  path?: string;
  since?: string;
  until?: string;
  skip?: number;
  limit?: number;
}

export interface BranchInfo {
  name: string;
  remote: boolean;
  current: boolean;
  upstream: string | null;
  target: string | null;
  time: number;
}

export interface TagInfo {
  name: string;
  target: string | null;
}

export interface RemoteInfo {
  name: string;
  url: string | null;
}

export interface StashInfo {
  index: number;
  name: string;
  message: string;
  time: number;
}

export interface Progress {
  op: string;
  path: string;
  line: string;
}

export interface BlameCommit {
  id: string;
  author: string;
  email: string;
  time: number;
  summary: string;
  previous: string | null;
  previousPath: string | null;
  path: string;
  uncommitted: boolean;
}

export interface BlameLine {
  commit: number;
  origLine: number;
  path: number;
  text: string;
}

export interface BlameResult {
  commits: BlameCommit[];
  paths: string[];
  lines: BlameLine[];
}

type FileRef = Pick<FileChange, 'path' | 'oldPath' | 'kind'>;

export const api = {
  configLoad: () => invoke<unknown>('config_load'),
  configSave: (value: unknown) => invoke<void>('config_save', { value }),
  backgroundSet: (src: string) => invoke<string>('background_set', { src }),
  backgroundLoad: (name: string) => invoke<string | null>('background_load', { name }),
  backgroundClear: () => invoke<void>('background_clear'),
  gitVersion: () => invoke<string>('git_version'),
  repoOpen: (path: string) => invoke<RepoInfo>('repo_open', { path }),
  repoInit: (path: string) => invoke<RepoInfo>('repo_init', { path }),
  repoClone: (url: string, path: string) => invoke<RepoInfo>('repo_clone', { url, path }),
  status: (path: string) => invoke<RepoStatus>('repo_status', { path }),
  workingDiff: (path: string, file: string, oldPath: string | null, ignoreWs: boolean, staged: boolean) =>
    invoke<FileDiff>('working_diff', { path, file, oldPath, ignoreWs, staged }),
  commitFiles: (path: string, id: string) => invoke<FileChange[]>('commit_files', { path, id }),
  commitFileDiff: (path: string, id: string, file: string, oldPath: string | null, ignoreWs: boolean) =>
    invoke<FileDiff>('commit_file_diff', { path, id, file, oldPath, ignoreWs }),
  log: (path: string, query: LogQuery) => invoke<CommitInfo[]>('log', { path, query }),
  commit: (path: string, message: string, amend: boolean) => invoke<void>('commit', { path, message, amend }),
  stageLines: (path: string, file: string, staged: boolean, selDel: number[], selAdd: number[]) =>
    invoke<void>('stage_lines', { path, file, staged, selDel, selAdd }),
  unstagePaths: (path: string, paths: string[]) => invoke<void>('unstage_paths', { path, paths }),
  discardWorktree: (path: string, files: FileRef[]) => invoke<void>('discard_worktree', { path, files }),
  discard: (path: string, files: FileRef[]) => invoke<void>('discard', { path, files }),
  headMessage: (path: string) => invoke<string>('head_message', { path }),
  undoCommit: (path: string) => invoke<string>('undo_commit', { path }),
  reset: (path: string, target: string, mode: 'soft' | 'mixed' | 'hard' | 'keep') =>
    invoke<void>('reset', { path, target, mode }),
  stagePaths: (path: string, paths: string[]) => invoke<void>('stage_paths', { path, paths }),
  gitignoreAdd: (path: string, pattern: string) => invoke<void>('gitignore_add', { path, pattern }),
  fetch: (path: string) => invoke<void>('fetch', { path }),
  pull: (path: string, mode: PullMode, autostash: boolean) => invoke<void>('pull', { path, mode, autostash }),
  targetInfo: (path: string, remote: string, target: string | null) => invoke<TargetInfo>('target_info', { path, remote, target }),
  forgeDetect: (path: string, overrides: Record<string, string>) => invoke<ForgeRemote | null>('forge_detect', { path, overrides }),
  forgeConnect: (target: ForgeTarget, token: string) => invoke<ForgeAccount>('forge_connect', { target, token }),
  forgeAccount: (target: ForgeTarget) => invoke<ForgeAccount>('forge_account', { target }),
  forgeDisconnect: (host: string) => invoke<void>('forge_disconnect', { host }),
  forgeHasToken: (host: string) => invoke<boolean>('forge_has_token', { host }),
  forgeProject: (target: ForgeTarget) => invoke<ForgeProject>('forge_project', { target }),
  forgeBranches: (target: ForgeTarget, search: string) => invoke<string[]>('forge_branches', { target, search }),
  forgeMembers: (target: ForgeTarget, page: number) => invoke<MembersPage>('forge_members', { target, page }),
  forgeOpenMr: (target: ForgeTarget, branch: string) => invoke<MrInfo | null>('forge_open_mr', { target, branch }),
  forgeCreateMr: (target: ForgeTarget, request: CreateMrRequest) => invoke<MrCreated>('forge_create_mr', { target, request }),
  forgeCheckReviewer: (target: ForgeTarget, query: string) => invoke<ReviewerCheck>('forge_check_reviewer', { target, query }),
  push: (path: string, force = false) => invoke<void>('push', { path, force }),
  rebaseOnto: (path: string, onto: string, from: string | null, autostash: boolean) =>
    invoke<void>('rebase_onto', { path, onto, from, autostash }),
  mrText: (path: string, base: string | null) => invoke<MrText | null>('mr_text', { path, base }),
  guessBase: (path: string, remote: string, exclude: string[]) => invoke<string | null>('guess_base', { path, remote, exclude }),
  forgeWatch: (target: ForgeTarget, since: string | null) =>
    invoke<{ me: string; items: import('./mrwatch.svelte').WatchedMr[] }>('forge_watch', { target, since }),
  forgeRetargetMr: (target: ForgeTarget, number: number, branch: string) =>
    invoke<MrInfo>('forge_retarget_mr', { target, number, branch }),
  branches: (path: string) => invoke<BranchInfo[]>('branches', { path }),
  checkout: (path: string, name: string, remote: boolean) => invoke<void>('checkout', { path, name, remote }),
  branchCreate: (path: string, name: string, start: string | null, checkout: boolean) =>
    invoke<void>('branch_create', { path, name, start, checkout }),
  branchRename: (path: string, old: string, newName: string) =>
    invoke<void>('branch_rename', { path, old, new: newName }),
  branchDelete: (path: string, name: string, remote: boolean, force: boolean) =>
    invoke<void>('branch_delete', { path, name, remote, force }),
  tags: (path: string) => invoke<TagInfo[]>('tags', { path }),
  tagCreate: (path: string, name: string, target: string | null) => invoke<void>('tag_create', { path, name, target }),
  tagDelete: (path: string, name: string) => invoke<void>('tag_delete', { path, name }),
  tagPush: (path: string, remote: string, name: string) => invoke<void>('tag_push', { path, remote, name }),
  remotes: (path: string) => invoke<RemoteInfo[]>('remotes', { path }),
  remoteOp: (path: string, op: 'add' | 'set-url' | 'rename' | 'remove', name: string, value: string | null) =>
    invoke<void>('remote_op', { path, op, name, value }),
  stashList: (path: string) => invoke<StashInfo[]>('stash_list', { path }),
  stashOp: (path: string, op: 'push' | 'apply' | 'pop' | 'drop', index: number, message: string | null) =>
    invoke<void>('stash_op', { path, op, index, message }),
  conflictOp: (path: string, op: 'abort' | 'continue' | 'skip') => invoke<void>('conflict_op', { path, op }),
  predictMerge: (path: string, branch: string) => invoke<Prediction>('predict_merge', { path, branch }),
  predictPick: (path: string, commits: string[]) => invoke<Prediction[]>('predict_pick', { path, commits }),
  predictRevert: (path: string, commit: string, mainline: number | null) => invoke<Prediction>('predict_revert', { path, commit, mainline }),
  inHead: (path: string, commit: string) => invoke<boolean>('in_head', { path, commit }),
  cherryPick: (path: string, commits: string[], commit: boolean, recordOrigin: boolean) =>
    invoke<void>('cherry_pick', { path, commits, commit, recordOrigin }),
  revertCommit: (path: string, commit: string, mainline: number | null, doCommit: boolean) =>
    invoke<void>('revert_commit', { path, commit, mainline, doCommit }),
  mergeBranch: (path: string, branch: string, mode: MergeMode, message: string) =>
    invoke<void>('merge_branch', { path, branch, mode, message }),
  checkoutDetached: (path: string, commit: string) => invoke<void>('checkout_detached', { path, commit }),
  editCommits: (path: string, base: string | null, steps: EditStep[], autostash: boolean) =>
    invoke<void>('edit_commits', { path, base, steps, autostash }),
  blame: (path: string, file: string, rev: string | null, detectMoves: boolean) =>
    invoke<BlameResult>('blame', { path, file, rev, detectMoves }),
  worktreeList: (path: string, changes: boolean) => invoke<WorktreeInfo[]>('worktree_list', { path, changes }),
  worktreeAdd: (path: string, dir: string, mode: WorktreeMode, target: string, newBranch: string | null) =>
    invoke<RepoInfo>('worktree_add', { path, dir, mode, target, newBranch }),
  worktreeRemove: (path: string, dir: string, force: boolean) => invoke<void>('worktree_remove', { path, dir, force }),
  worktreePrune: (path: string) => invoke<void>('worktree_prune', { path }),
  worktreeLock: (path: string, dir: string, lock: boolean, reason: string | null) =>
    invoke<void>('worktree_lock', { path, dir, lock, reason }),
  fileLines: (path: string, file: string, source: string) => invoke<string[]>('file_lines', { path, file, source }),
  patchCheck: (path: string, files: string[], stage: boolean, ignoreWs: boolean) =>
    invoke<PatchCheck>('patch_check', { path, files, stage, ignoreWs }),
  patchApply: (path: string, files: string[], mode: PatchApplyMode, strip: number, lf: boolean, ignoreWs: boolean) =>
    invoke<boolean>('patch_apply', { path, files, mode, strip, lf, ignoreWs }),
  openEditor: (editor: string, target: string) => invoke<void>('open_editor', { editor, target }),
  terminals: () => invoke<TerminalInfo[]>('terminals'),
  openTerminal: (path: string, kind: string, command: string) => invoke<void>('open_terminal', { path, kind, command }),
  reveal: (target: string) => invoke<void>('reveal', { target }),
  openUrl: (url: string) => invoke<void>('open_url', { url }),
};
