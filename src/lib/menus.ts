import { api, type CommitInfo } from './api';
import { app, type MenuItem } from './state.svelte';
import { t } from './i18n';
import { history } from './history.svelte';

export function commitMenu(e: MouseEvent, c: CommitInfo) {
  history.selected = c.id;
  const path = app.path!;
  const tags = c.refs.filter((r) => r.startsWith('tag: ')).map((r) => r.slice(5));
  const items: MenuItem[] = [
    { label: t('history.copySha'), action: () => app.copy(c.id) },
    { label: t('branch.createFrom'), action: () => app.openCreateBranch(c.id) },
    { label: t('wt.atCommit'), action: () => app.openNewWorktree('detach', c.id) },
    {
      label: t('history.createTag'),
      action: async () => {
        const name = await app.prompt(t('history.createTag'));
        if (!name) return;
        await app.run('tag', () => api.tagCreate(path, name.trim(), c.id));
        await app.refreshAll();
      },
    },
  ];
  const st = app.status;
  if (st && !st.unborn) {
    const branch = st.detached ? 'HEAD' : (st.branch ?? 'HEAD');
    items.push({ separator: true });
    items.push({
      label: t('history.reset', { branch }),
      disabled: st.state !== 'clean',
      children: (['soft', 'mixed', 'hard'] as const).map((mode) => ({
        label: t(`history.reset.${mode}`),
        danger: mode === 'hard',
        action: () => resetTo(path, c, mode, branch),
      })),
    });
  }  if (tags.length) items.push({ separator: true });
  for (const tag of tags) {
    items.push({
      label: t('history.pushTag', { name: tag }),
      disabled: !app.status?.hasRemote,
      action: async () => {
        await app.run('push', () => api.tagPush(path, app.remoteName, tag));
      },
    });
    items.push({
      label: t('history.deleteTag', { name: tag }),
      danger: true,
      action: async () => {
        await app.run('tag', () => api.tagDelete(path, tag));
        await app.refreshAll();
      },
    });
  }
  app.openMenu(e, items);
}

async function resetTo(path: string, c: CommitInfo, mode: 'soft' | 'mixed' | 'hard', branch: string) {
  const msg = t(`history.reset.confirm.${mode}`, { branch, sha: c.shortId, summary: c.summary });
  if (!(await app.confirm(msg, { danger: mode === 'hard', okLabel: t('history.reset.ok') }))) return;
  await app.run('reset', () => api.reset(path, c.id, mode));
  await app.refreshAll();
}
