// Gruppen rechts neben der Liste, mit echter Anzahl, und darunter der Knopf zu DarkCraft.
import { useMutation } from '@tanstack/react-query';
import { useState } from 'react';
import { useT, type MessageKey } from '../../i18n';
import type { InstanceView } from '../../lib/game';
import { updateInstance } from '../../lib/instance';
import { inGroup, ownGroup, ownGroups, type GroupId } from '../../lib/profiles';
import { useListFilter } from '../../stores/listFilter';
import { usePlayer } from '../../stores/player';
import { useGameErrorText } from '../gameText';
import { Icon, type IconName } from '../Icon';
import { Picture } from '../Picture';
import { useSignedIn } from '../usePlay';
import { useAuth } from '../../stores/auth';
import { Alert, Dialog, Labelled, Pick } from '../ui';
import { useDarkCraft, useProfileActions } from './useProfiles';

const FIXED: { id: GroupId; icon: IconName; label: MessageKey }[] = [
  { id: 'all', icon: 'grid', label: 'group.all' },
  { id: 'darkcraft', icon: 'moon', label: 'group.darkcraft' },
  { id: 'server', icon: 'server', label: 'group.server' },
  { id: 'packs', icon: 'package', label: 'group.packs' },
];

export function useGroups(profiles: InstanceView[]) {
  const t = useT();
  const fixed = FIXED.map((g) => ({ ...g, name: t(g.label), count: profiles.filter((p) => inGroup(p, g.id)).length, own: false }));
  const own = ownGroups(profiles).map(({ name, count }) => ({ id: ownGroup(name), icon: 'folder' as IconName, name, count, own: true }));
  return { fixed, own };
}

export function GroupColumn({ profiles }: { profiles: InstanceView[] }) {
  const t = useT();
  const { group, set } = useListFilter();
  const { fixed, own } = useGroups(profiles);
  const [editing, setEditing] = useState<string | null>(null);
  const row = (g: { id: GroupId; icon: IconName; name: string; count: number }) => (
    <button type="button" aria-pressed={group === g.id} onClick={() => set({ group: g.id })} className="dbl-group min-w-0 flex-1">
      <Icon name={g.icon} size={13} />
      <span className="min-w-0 truncate">{g.name}</span>
      <b>{g.count}</b>
    </button>
  );
  return (
    <aside aria-label={t('group.title')} className="dbl-scroll relative hidden w-[calc(240*var(--u))] flex-none flex-col overflow-y-auto border-l border-border bg-panel px-3.5 py-4 @[60rem]/main:flex">
      <h2 className="dbl-px px-2 pt-1 pb-3 text-text-muted">{t('group.title')}</h2>
      <ul>
        {fixed.map((g) => (
          <li key={g.id} className="flex">
            {row(g)}
          </li>
        ))}
      </ul>
      <ul className="mt-2 border-t border-border pt-2">
        {own.map((g) => (
          <li key={g.id} className="group flex items-center">
            {row(g)}
            <button type="button" aria-label={t('group.edit', { name: g.name })} title={t('group.edit', { name: g.name })} onClick={() => setEditing(g.name)} className="dbl-ico opacity-60 hover:opacity-100 focus-visible:opacity-100">
              <Icon name="pencil" size={12} />
            </button>
          </li>
        ))}
        <li>
          <button type="button" disabled={profiles.length === 0} onClick={() => setEditing('')} className="dbl-group text-text-muted disabled:cursor-not-allowed disabled:opacity-50">
            <Icon name="plus" size={13} />
            {t('group.new')}
          </button>
        </li>
      </ul>
      <DarkCraftCard />
      {editing !== null && <GroupDialog name={editing} profiles={profiles} onClose={() => setEditing(null)} />}
    </aside>
  );
}

/** Schmales Fenster: dieselben Gruppen als Auswahl über der Liste. */
export function GroupPick({ profiles }: { profiles: InstanceView[] }) {
  const t = useT();
  const { group, set } = useListFilter();
  const { fixed, own } = useGroups(profiles);
  return (
    <Pick label={t('group.one')} value={group} onChange={(e) => set({ group: e.target.value as GroupId })}>
      {[...fixed, ...own].map((g) => (
        <option key={g.id} value={g.id}>
          {g.name} ({g.count})
        </option>
      ))}
    </Pick>
  );
}

export function useDarkCraftStart() {
  const signedIn = useSignedIn();
  const openLogin = useAuth((s) => s.open);
  const { ready, start } = useDarkCraft();
  const pending = usePlayer((s) => s.pending !== null);
  const m = useMutation({ mutationFn: async () => (signedIn ? start() : openLogin()) });
  return { disabled: !ready || m.isPending || pending, start: () => m.mutate() };
}

function DarkCraftCard() {
  const t = useT();
  const { disabled, start } = useDarkCraftStart();
  return (
    <section aria-label="DarkCraft" className="mt-auto pt-4">
      <div className="dbl-row">
        <div className="dbl-world flex h-[calc(104*var(--u))] items-end px-3 pb-1">
          <h2 className="dbl-px dbl-px-24 dbl-glow-text text-white">DarkCraft</h2>
        </div>
        <p className="dbl-info px-3 pt-1.5 pb-3">{t('darkcraft.text')}</p>
        <div className="flex px-2.5 pb-3">
          <button type="button" disabled={disabled} onClick={start} className="dbl-btn dbl-btn--big dbl-btn--glow min-w-0 flex-1">
            <Icon name="play" size={12} />
            {t('darkcraft.go')}
          </button>
        </div>
      </div>
    </section>
  );
}

/** Gruppe anlegen (leerer Name), umbenennen, Profile hinein und heraus, auflösen. */
function GroupDialog({ name, profiles, onClose }: { name: string; profiles: InstanceView[]; onClose: () => void }) {
  const t = useT();
  const errText = useGameErrorText();
  const { reload } = useProfileActions();
  const { group, set } = useListFilter();
  const [title, setTitle] = useState(name);
  const [chosen, setChosen] = useState(() => new Set(profiles.filter((p) => name !== '' && p.group === name).map((p) => p.id)));
  const wanted = title.trim();
  const taken = wanted !== name && profiles.some((p) => p.group === wanted);

  const put = async (target: (p: InstanceView) => string | null) => {
    try {
      for (const p of profiles) {
        const next = target(p);
        if (next !== p.group) await updateInstance(p.id, { group: next });
      }
    } finally {
      await reload();
    }
  };
  const save = useMutation({
    mutationFn: () => put((p) => (chosen.has(p.id) ? wanted : p.group === name && name !== '' ? null : p.group)),
    onSuccess: () => {
      if (group === ownGroup(name) || name === '') set({ group: ownGroup(wanted) });
      onClose();
    },
  });
  // Die Profile bleiben, nur die Gruppe gibt es danach nicht mehr.
  const dissolve = useMutation({
    mutationFn: () => put((p) => (p.group === name ? null : p.group)),
    onSuccess: () => {
      if (group === ownGroup(name)) set({ group: 'all' });
      onClose();
    },
  });
  const busy = save.isPending || dissolve.isPending;
  const error = save.error ?? dissolve.error;
  return (
    <Dialog title={name ? t('group.edit', { name }) : t('group.new')} onClose={onClose} busy={busy} width={460}>
      <form
        className="grid grid-cols-1 gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (wanted && !taken && chosen.size > 0) save.mutate();
        }}
      >
        <Labelled label={t('instances.name')}>{(id) => <input id={id} value={title} maxLength={32} onChange={(e) => setTitle(e.target.value)} className="dbl-input" />}</Labelled>
        <fieldset className="grid grid-cols-1 gap-1">
          <legend className="mb-2 text-sm font-semibold">{t('group.members')}</legend>
          {profiles.map((p) => (
            <label key={p.id} className="flex cursor-pointer items-center gap-3 px-2 py-1 hover:bg-surface-hover">
              <input
                type="checkbox"
                checked={chosen.has(p.id)}
                onChange={(e) => {
                  const next = new Set(chosen);
                  if (e.target.checked) next.add(p.id);
                  else next.delete(p.id);
                  setChosen(next);
                }}
              />
              <Picture profile={p} size={30} />
              <span className="min-w-0 flex-1 truncate">{p.name}</span>
              {p.group && p.group !== name && <span className="text-xs text-text-muted">{p.group}</span>}
            </label>
          ))}
        </fieldset>
        {taken && <Alert>{t('group.taken')}</Alert>}
        {error != null && <Alert>{errText(error)}</Alert>}
        <div className="dbl-foot">
          {name && (
            <button type="button" disabled={busy} onClick={() => dissolve.mutate()} className="dbl-btn dbl-btn--second mr-auto">
              {t('group.dissolve')}
            </button>
          )}
          <button type="button" disabled={busy} onClick={onClose} className="dbl-btn dbl-btn--second">
            {t('versions.cancel')}
          </button>
          <button type="submit" disabled={busy || !wanted || taken || chosen.size === 0} className="dbl-btn">
            {t('instanceSettings.save')}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
