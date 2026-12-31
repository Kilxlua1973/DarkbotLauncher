// Ein Profil: oben Bild, Name und „Spielen“, darunter die Reiter mit allem, was drinsteckt.
import { useQuery } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { ContentTab, useContent } from '../components/content/ContentTab';
import { FilesTab } from '../components/content/FilesTab';
import { ShotGrid } from '../components/content/Shots';
import { WorldsTab } from '../components/content/WorldsTab';
import { LogsTab } from '../components/GameLog';
import { useGameErrorText } from '../components/gameText';
import { Header } from '../components/Header';
import { Icon } from '../components/Icon';
import { Picture } from '../components/Picture';
import { loaderText, PlayStop, ProfileState, useLastPlayed } from '../components/profiles/ProfileRow';
import { ConfirmRemove, ProfileSettingsDialog } from '../components/profiles/ProfileSettings';
import { useProfileActions, useProfiles } from '../components/profiles/useProfiles';
import { Alert, Dialog, Menu, Pick, Waiting } from '../components/ui';
import { useNow } from '../components/useNow';
import { useT } from '../i18n';
import { listShots, listWorlds, shotsKey, worldsKey } from '../lib/content';
import type { InstanceView } from '../lib/game';
import { useGame } from '../stores/game';
import { PROFILE_TABS, useNav, type ProfileTab } from '../stores/navigation';

export function Profile() {
  const t = useT();
  const errText = useGameErrorText();
  const id = useNav((s) => s.profile);
  const go = useNav((s) => s.go);
  const list = useProfiles();
  const profile = list.data?.instances.find((p) => p.id === id);
  const gone = list.data !== undefined && !profile;
  // Es wurde gelöscht (auch über „Zurück“ erreicht): Dann gibt es hier nichts zu sehen.
  useEffect(() => {
    if (gone) go('instances');
  }, [gone, go]);
  if (!profile) {
    return (
      <>
        <Header title={t('nav.instances')} />
        <div className="p-6">{list.error ? <Alert>{errText(list.error)}</Alert> : <Waiting />}</div>
      </>
    );
  }
  return <Open key={profile.id} profile={profile} />;
}

function Open({ profile }: { profile: InstanceView }) {
  const t = useT();
  const { tab, go } = useNav();
  const now = useNow(30);
  const lastPlayed = useLastPlayed();
  const { change, openFolder, copy, exportZip, shortcut, remove } = useProfileActions();
  const running = useGame((s) => s.slots[profile.id]?.status === 'running') || profile.running;
  const [settings, setSettings] = useState(false);
  const [removing, setRemoving] = useState(false);
  const [world, setWorld] = useState<string | null>(null);

  const { id } = profile;
  const counts: Partial<Record<ProfileTab, number>> = {
    mods: useContent({ id, kind: 'mod', world: null }).data?.items.length,
    packs: useContent({ id, kind: 'resource-pack', world: null }).data?.items.length,
    shaders: useContent({ id, kind: 'shader', world: null }).data?.items.length,
    worlds: useQuery({ queryKey: worldsKey(id), queryFn: () => listWorlds(id) }).data?.length,
    shots: useQuery({ queryKey: shotsKey(id), queryFn: () => listShots(id) }).data?.length,
  };
  const show = (next: ProfileTab) => go('profile', { profile: id, tab: next });
  const onKeyDown = (e: React.KeyboardEvent) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const next = PROFILE_TABS[(PROFILE_TABS.indexOf(tab) + step + PROFILE_TABS.length) % PROFILE_TABS.length] as ProfileTab;
    show(next);
    document.getElementById(`tab-${next}`)?.focus();
  };

  return (
    <>
      <Header
        actions={
          <>
            <PlayStop profile={profile} wide={false} />
            <button type="button" aria-label={t('profile.settingsOf', { name: profile.name })} title={t('instanceSettings.title')} onClick={() => setSettings(true)} className="dbl-btn dbl-btn--second dbl-btn--icon">
              <Icon name="gear" size={14} />
            </button>
            <Menu
              label={t('content.menuOf', { name: profile.name })}
              items={[
                { icon: profile.favorite ? 'star' : 'starline', label: t(profile.favorite ? 'profile.unfavorite' : 'instanceSettings.favorite'), run: () => void change(id, { favorite: !profile.favorite }) },
                { icon: 'folder', label: t('instanceSettings.openFolder'), run: () => void openFolder(profile) },
                { icon: 'link', label: t('instanceSettings.shortcut'), run: () => void shortcut(profile) },
                { icon: 'copy', label: t('instanceSettings.duplicate'), run: () => void copy(profile), disabled: running },
                { icon: 'export', label: t('instanceSettings.export'), run: () => void exportZip(profile), disabled: running },
                { icon: 'trash', label: t('instances.delete'), run: () => setRemoving(true), disabled: running, bad: true },
              ]}
            />
          </>
        }
      >
        <Picture profile={profile} size={42} />
        <div className="min-w-0">
          <h1 className="dbl-px truncate">{profile.name}</h1>
          <p className="dbl-info flex-nowrap overflow-hidden">
            <span>
              <Icon name="cube" size={11} />
              {profile.minecraft}
            </span>
            <span>
              <Icon name="layers" size={11} />
              {loaderText(profile)}
            </span>
            <span className="hidden! @[68rem]/main:inline-flex!">
              <Icon name="clock" size={11} />
              {lastPlayed(profile, now)}
              {profile.playtimeSecs >= 360 && ` · ${t('instances.playtime', { hours: (profile.playtimeSecs / 3600).toFixed(1) })}`}
            </span>
          </p>
        </div>
      </Header>
      <div className="flex min-h-0 flex-1 flex-col px-6 pt-3">
        <div role="tablist" aria-label={t('tab.title')} onKeyDown={onKeyDown} className="dbl-tabs">
          {PROFILE_TABS.map((p) => (
            <button key={p} id={`tab-${p}`} type="button" role="tab" aria-selected={p === tab} aria-controls="tab-panel" tabIndex={p === tab ? 0 : -1} onClick={() => show(p)} className="dbl-px">
              {t(`tab.${p}`)}
              {counts[p] !== undefined && counts[p] > 0 && <small>{counts[p]}</small>}
            </button>
          ))}
        </div>
        <div
          id="tab-panel"
          role="tabpanel"
          aria-labelledby={`tab-${tab}`}
          className={`dbl-scroll relative -mr-6 flex min-h-0 flex-1 flex-col pr-6 pb-5 ${tab === 'logs' ? 'overflow-hidden' : 'overflow-y-auto'}`}
        >
          <div className="flex flex-col gap-2 pt-3 empty:hidden">{tab !== 'mods' && <ProfileState profile={profile} />}</div>
          {tab === 'mods' && <ContentTab profile={profile} kind="mod" />}
          {tab === 'packs' && <ContentTab profile={profile} kind="resource-pack" />}
          {tab === 'shaders' && <ContentTab profile={profile} kind="shader" />}
          {tab === 'datapacks' && <DataPacks profile={profile} world={world} onWorld={setWorld} />}
          {tab === 'worlds' && (
            <WorldsTab
              profile={profile}
              onDataPacks={(w) => {
                setWorld(w);
                show('datapacks');
              }}
            />
          )}
          {tab === 'shots' && <Shots id={id} />}
          {tab === 'logs' && <LogsTab id={id} />}
          {tab === 'files' && <FilesTab id={id} />}
        </div>
      </div>
      {settings && <ProfileSettingsDialog id={id} onClose={() => setSettings(false)} />}
      {removing && (
        <Dialog title={t('instances.delete')} onClose={() => setRemoving(false)} width={480}>
          <ConfirmRemove
            name={profile.name}
            linked={profile.linked}
            onNo={() => setRemoving(false)}
            onYes={() => {
              setRemoving(false);
              void remove(profile);
            }}
          />
        </Dialog>
      )}
    </>
  );
}

/** Datenpakete gehören zu einer Welt. */
function DataPacks({ profile, world, onWorld }: { profile: InstanceView; world: string | null; onWorld: (w: string) => void }) {
  const t = useT();
  const errText = useGameErrorText();
  const worlds = useQuery({ queryKey: worldsKey(profile.id), queryFn: () => listWorlds(profile.id) });
  const chosen = worlds.data?.find((w) => w.folder === world) ?? worlds.data?.[0];
  if (worlds.isPending) return <Waiting />;
  if (worlds.error) return <Alert>{errText(worlds.error)}</Alert>;
  if (!chosen) return <p className="pt-4 text-sm text-text-muted">{t('content.noWorld')}</p>;
  return (
    <>
      <div className="pt-4">
        <Pick label={t('instanceSettings.qpWorld')} value={chosen.folder} onChange={(e) => onWorld(e.target.value)}>
          {worlds.data.map((w) => (
            <option key={w.folder} value={w.folder}>
              {w.name}
            </option>
          ))}
        </Pick>
      </div>
      <ContentTab key={chosen.folder} profile={profile} kind="data-pack" world={chosen.folder} />
    </>
  );
}

function Shots({ id }: { id: string }) {
  const t = useT();
  const errText = useGameErrorText();
  const list = useQuery({ queryKey: shotsKey(id), queryFn: () => listShots(id) });
  if (list.isPending) return <Waiting />;
  if (list.error) return <Alert>{errText(list.error)}</Alert>;
  if (list.data.length === 0) return <p className="pt-4 text-sm text-text-muted">{t('shot.none')}</p>;
  return (
    <div className="pt-4">
      <ShotGrid shots={list.data.map((s) => ({ ...s, id }))} />
    </div>
  );
}
