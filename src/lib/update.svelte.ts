import { Channel, invoke } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { app } from './state.svelte';

export interface UpdateInfo {
  version: string;
  currentVersion: string;
  notes: string | null;
  date: string | null;
  size: number | null;
  minimumVersion: string | null;
  ready: boolean;
}

type Status = 'idle' | 'checking' | 'none' | 'available' | 'downloading' | 'ready';

const CHECK_EVERY = 6 * 60 * 60 * 1000;

class Updater {
  status: Status = $state('idle');
  info: UpdateInfo | null = $state(null);
  current = $state('');
  downloaded = $state(0);
  total: number | null = $state(null);
  error: string | null = $state(null);
  lastChecked: number | null = $state(null);
  /** The centered "close RGit to update" dialog. */
  promptOpen = $state(false);

  get hasUpdate() {
    return this.status === 'available' || this.status === 'downloading' || this.status === 'ready';
  }

  async init() {
    this.current = await getVersion().catch(() => '');
    if (app.config.autoCheckUpdates) await this.check(true);
    setInterval(() => {
      if (app.config.autoCheckUpdates && this.status !== 'downloading' && this.status !== 'ready') this.check(true);
    }, CHECK_EVERY);
  }

  /** `silent` checks (startup, timer) keep the previous state when they fail. */
  async check(silent = false) {
    if (this.status === 'checking' || this.status === 'downloading') return;
    const before = this.status;
    this.status = 'checking';
    this.error = null;
    try {
      const info = await invoke<UpdateInfo | null>('update_check');
      this.info = info;
      this.status = !info ? 'none' : info.ready ? 'ready' : 'available';
      this.lastChecked = Date.now();
    } catch (e) {
      this.status = before;
      if (!silent) this.error = String(e);
    }
  }

  async download() {
    if (this.status !== 'available') return;
    this.status = 'downloading';
    this.downloaded = 0;
    this.total = this.info?.size ?? null;
    this.error = null;
    const onProgress = new Channel<{ downloaded: number; total: number | null }>();
    onProgress.onmessage = (p) => {
      this.downloaded = p.downloaded;
      if (p.total) this.total = p.total;
    };
    try {
      await invoke('update_download', { onProgress });
      this.status = 'ready';
      this.promptOpen = true;
    } catch (e) {
      this.status = 'available';
      if (String(e) !== 'cancelled') this.error = String(e);
    }
  }

  cancel() {
    invoke('update_cancel').catch(() => {});
  }

  /** Saves the commit message being written, then hands over to the installer, which closes RGit. */
  async installNow() {
    // The draft comes back with amend off, so keep the user's own text, not the last commit's message.
    const { summary, description } = app.draft.amend ? app.beforeAmend : app.draft;
    app.config.pendingDraft = app.path && (summary.trim() || description.trim()) ? { path: app.path, summary, description } : null;
    try {
      await invoke('config_save', { value: $state.snapshot(app.config) });
      await invoke('update_install', { restart: true });
    } catch (e) {
      app.error(e);
    }
  }
}

export const updater = new Updater();

export function formatSize(bytes: number): string {
  return `${(bytes / 1024 / 1024).toLocaleString(app.config.lang, { maximumFractionDigits: 1 })} MB`;
}
