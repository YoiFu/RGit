import { api, type CommitInfo } from './api';
import { app, type MenuItem } from './state.svelte';
import { t } from './i18n';
import { history } from './history.svelte';

export async function commitMenu(e: MouseEvent, c: CommitInfo) {
  // Stop the browser menu now: the items below wait for a quick git check first.
  e.preventDefault();
  e.stopPropagation();
  const path = app.path!;
  // Right-click inside a multi-selection: actions for all picked commits.
  if (history.picked.size > 1 && history.picked.has(c.id)) return pickedMenu(e, path);
  history.picked.clear();
  history.selected = c.id;
  const contained = await api.inHead(path, c.id).catch(() => false);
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
    const clean = st.state === 'clean';
    items.push({ separator: true });
    if (!contained) {
      items.push({ label: t('pick.menu', { branch }), action: () => app.openPick('cherry-pick', [c]), disabled: !clean });
    } else {
      items.push({ label: t('pick.revertMenu'), action: () => app.openPick('revert', [c]), disabled: !clean });
      if (c.id !== st.headId && st.branch) {
        items.push({ label: t('edit.menu'), action: () => app.openEditCommits(c.id, c.shortId), disabled: !clean });
      }
    }
    items.push({
      label: t('history.checkoutCommit'),
      disabled: !clean || (st.detached && st.headId === c.id),
      action: () => checkoutCommit(path, c),
    });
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

async function pickedMenu(e: MouseEvent, path: string) {
  const list = history.commits.filter((x) => history.picked.has(x.id));
  const inHead = await Promise.all(list.map((x) => api.inHead(path, x.id).catch(() => true)));
  const outside = list.filter((_, i) => !inHead[i]);
  const st = app.status;
  const branch = st?.branch ?? 'HEAD';
  app.openMenu(e, [
    {
      label: t('pick.menuN', { n: outside.length, branch }),
      disabled: !outside.length || st?.state !== 'clean',
      action: () => (app.openPick('cherry-pick', outside), history.picked.clear()),
    },
    { label: t('history.copyShas', { n: list.length }), action: () => app.copy(list.map((x) => x.id).join('\n')) },
    { separator: true },
    { label: t('changes.clearSelection'), action: () => history.picked.clear() },
  ]);
}

async function checkoutCommit(path: string, c: CommitInfo) {
  if (!(await app.confirm(t('history.checkoutConfirm', { sha: c.shortId }), { okLabel: t('history.checkoutCommit') }))) return;
  await app.run('checkout', () => api.checkoutDetached(path, c.id));
  await app.refreshAll();
}

async function resetTo(path: string, c: CommitInfo, mode: 'soft' | 'mixed' | 'hard', branch: string) {
  const msg = t(`history.reset.confirm.${mode}`, { branch, sha: c.shortId, summary: c.summary });
  if (!(await app.confirm(msg, { danger: mode === 'hard', okLabel: t('history.reset.ok') }))) return;
  await app.run('reset', () => api.reset(path, c.id, mode));
  await app.refreshAll();
}
