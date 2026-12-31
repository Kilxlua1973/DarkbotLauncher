// Einstellungen eines Profils: Name, Bild, Arbeitsspeicher, Versionen, Java, Fenster, Ziel beim Start,
// Erweitertes. Darunter die Befehle: Ordner, Protokoll, Kopieren, Exportieren, Verknüpfung, Löschen.
// Rust prüft vor dem Speichern jeden Wert noch einmal.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { open } from '@tauri-apps/plugin-dialog';
import { useEffect, useId, useState } from 'react';
import { useT } from '../../i18n';
import { listAccounts } from '../../lib/accounts';
import { setProfilePicture } from '../../lib/content';
import { INSTANCES_KEY, LOADER_KINDS, LOADER_NAMES, STARTABLE_LOADERS, type InstanceView, type LoaderKind } from '../../lib/game';
import {
  formatEnv,
  companionVersions,
  getInstance,
  isDangerousArg,
  joinArgs,
  memoryRange,
  minFor,
  parseEnv,
  splitArgs,
  systemMemory,
  updateInstance,
  type Instance,
  type LaunchBehaviorOverride,
  type QuickPlayTarget,
} from '../../lib/instance';
import { listJava, probeJava } from '../../lib/java';
import { ownGroups } from '../../lib/profiles';
import { defaultLoaderVersion, isStableVersion, listLoaderVersions, listVersions } from '../../lib/versions';
import { useGame } from '../../stores/game';
import { useNav } from '../../stores/navigation';
import { notify } from '../../stores/notices';
import { useSettings } from '../../stores/settings';
import { ACCOUNTS_KEY } from '../AccountMenu';
import { useGameErrorText } from '../gameText';
import { Icon, type IconName } from '../Icon';
import { builtinIcon, pixelPicture, Picture } from '../Picture';
import { Alert, Dialog, Labelled, Select, Waiting } from '../ui';
import { GroupField } from './GroupField';
import { PicturePicker, type PictureChoice } from './PicturePicker';
import { useProfileActions, useProfiles } from './useProfiles';

interface Form {
  name: string;
  minecraft: string;
  /** `vanilla`, `fabric` …; Loader, die nur aus einem Import kommen, bleiben, wie sie sind. */
  loaderKind: string;
  loaderVersion: string;
  group: string;
  maxMb: number;
  javaMode: 'auto' | 'custom';
  javaPath: string;
  account: string;
  customResolution: boolean;
  width: number;
  height: number;
  fullscreen: boolean;
  launchBehavior: string;
  qpKind: 'none' | 'world' | 'server' | 'realm';
  qpValue: string;
  gameMenu: boolean;
  jvmText: string;
  envText: string;
  linked: string;
}

function toForm(i: Instance): Form {
  const qp = i.quickPlay;
  return {
    name: i.name,
    minecraft: i.game.minecraft,
    loaderKind: i.game.loader.kind,
    loaderVersion: i.game.loader.version ?? '',
    group: i.group ?? '',
    maxMb: i.memory.maxMb,
    javaMode: i.java.mode,
    javaPath: i.java.mode === 'custom' ? i.java.path : '',
    account: i.account ?? '',
    customResolution: i.resolution != null,
    width: i.resolution?.width ?? 1280,
    height: i.resolution?.height ?? 720,
    fullscreen: i.resolution?.fullscreen ?? false,
    launchBehavior: i.launchBehavior ?? '',
    qpKind: qp?.kind ?? 'none',
    qpValue: qp?.kind === 'world' ? qp.name : qp?.kind === 'server' ? qp.address : qp?.kind === 'realm' ? qp.id : '',
    gameMenu: i.gameMenu,
    jvmText: joinArgs(i.jvmArgs),
    envText: formatEnv(i.env),
    linked: i.linkedGameDir ?? '',
  };
}

function toPatch(f: Form, original: Instance): Partial<Instance> {
  let quickPlay: QuickPlayTarget | null = null;
  const v = f.qpValue.trim();
  if (f.qpKind === 'world' && v) quickPlay = { kind: 'world', name: v };
  if (f.qpKind === 'server' && v) quickPlay = { kind: 'server', address: v };
  if (f.qpKind === 'realm' && v) quickPlay = { kind: 'realm', id: v };
  return {
    name: f.name.trim(),
    game: STARTABLE_LOADERS.includes(original.game.loader.kind)
      ? { minecraft: f.minecraft, loader: f.loaderKind === 'vanilla' ? { kind: 'vanilla' } : { kind: f.loaderKind, version: f.loaderVersion } }
      : { ...original.game, minecraft: f.minecraft },
    group: f.group.trim() || null,
    // Ein eigenes Minimum bleibt, solange es unter das neue Maximum passt.
    memory: { minMb: original.memory.minMb <= f.maxMb ? original.memory.minMb : minFor(f.maxMb), maxMb: f.maxMb },
    java: f.javaMode === 'custom' && f.javaPath.trim() ? { mode: 'custom', path: f.javaPath.trim() } : { mode: 'auto' },
    account: f.account || null,
    resolution: f.customResolution ? { width: f.width, height: f.height, fullscreen: f.fullscreen } : null,
    launchBehavior: (f.launchBehavior || null) as LaunchBehaviorOverride,
    quickPlay,
    gameMenu: f.gameMenu,
    jvmArgs: splitArgs(f.jvmText),
    env: parseEnv(f.envText),
    linkedGameDir: f.linked.trim() || null,
  };
}

/** Nur, was sich gegenüber dem geladenen Stand unterscheidet: So überschreibt das Speichern nichts, was
 * inzwischen woanders geändert wurde (Stern in der Liste), und unberührte JVM-Argumente bleiben gleich. */
function changedPatch(f: Form, initial: Form, original: Instance): Partial<Instance> {
  const now = toPatch(f, original) as Record<string, unknown>;
  const before = toPatch(initial, original) as Record<string, unknown>;
  return Object.fromEntries(Object.entries(now).filter(([k, v]) => JSON.stringify(v) !== JSON.stringify(before[k]))) as Partial<Instance>;
}

export function ProfileSettingsDialog({ id, onClose }: { id: string; onClose: () => void }) {
  const t = useT();
  const list = useProfiles();
  const profile = list.data?.instances.find((p) => p.id === id);
  // Gelöscht, während das Fenster offen war (Papierkorb hier oder woanders).
  const gone = list.data !== undefined && !profile;
  useEffect(() => {
    if (gone) onClose();
  }, [gone, onClose]);
  return (
    <Dialog title={t('instanceSettings.of', { name: profile?.name ?? '' })} onClose={onClose} width={640} sticky>
      <ProfileSettings id={id} onClose={onClose} />
    </Dialog>
  );
}

/** Eines der Pixelbilder steht angekreuzt in der Auswahl; ein eigenes Bild kommt dort zusätzlich hin. */
const builtinOf = (p: InstanceView): PictureChoice | null => {
  const name = pixelPicture(p);
  return name && { kind: 'builtin', name };
};
const gb = (mb: number, language: string) => (mb / 1024).toLocaleString(language, { maximumFractionDigits: 1 });

/** Loaders that take our mod for the menu in the game. */
const MENU_LOADERS = ['fabric', 'quilt'];

function GameMenuSwitch({ on, possible, versions, onChange }: { on: boolean; possible: boolean; versions: string[]; onChange: (on: boolean) => void }) {
  const t = useT();
  const hint = useId();
  return (
    <div className="grid grid-cols-1 gap-1">
      <label className="flex items-center gap-2 text-sm">
        <input type="checkbox" checked={possible && on} disabled={!possible} aria-describedby={hint} onChange={(e) => onChange(e.target.checked)} />
        {t('instanceSettings.gameMenu')}
      </label>
      <p id={hint} className="text-xs text-text-muted">
        {possible ? t('instanceSettings.gameMenuHint') : t('instanceSettings.gameMenuNot', { versions: versions.join(', ') })}
      </p>
    </div>
  );
}

export function ProfileSettings({ id, onClose }: { id: string; onClose: () => void }) {
  const t = useT();
  const qc = useQueryClient();
  const errText = useGameErrorText();
  const language = useSettings((s) => s.language);
  const profiles = useProfiles().data?.instances ?? [];
  const profile = profiles.find((p) => p.id === id);
  const running = useGame((s) => s.slots[id]?.status === 'running') || profile?.running === true;
  const ramId = useId();
  const inst = useQuery({ queryKey: ['instance', id], queryFn: () => getInstance(id) });
  const mem = useQuery({ queryKey: ['system-memory'], queryFn: systemMemory, staleTime: Infinity });
  const versions = useQuery({ queryKey: ['versions', false, false], queryFn: () => listVersions(false, false), staleTime: 10 * 60 * 1000 });
  const accounts = useQuery({ queryKey: ACCOUNTS_KEY, queryFn: listAccounts });
  const java = useQuery({ queryKey: ['java'], queryFn: listJava, staleTime: 60 * 1000 });
  const withMenu = useQuery({ queryKey: ['companion'], queryFn: companionVersions, staleTime: Infinity });
  const [form, setForm] = useState<Form | null>(null);
  const [initial, setInitial] = useState<Form | null>(null);
  const [picture, setPicture] = useState<PictureChoice | null>(null);
  const editableLoader = inst.data != null && STARTABLE_LOADERS.includes(inst.data.game.loader.kind);
  const withLoader = editableLoader && form != null && form.loaderKind !== 'vanilla';
  const loaderVersions = useQuery({
    queryKey: ['loaderVersions', form?.loaderKind, form?.minecraft],
    queryFn: () => listLoaderVersions(form?.loaderKind as LoaderKind, form?.minecraft ?? ''),
    enabled: withLoader,
    staleTime: 10 * 60 * 1000,
  });
  useEffect(() => {
    if (inst.data && !form) {
      setForm(toForm(inst.data));
      setInitial(toForm(inst.data));
    }
  }, [inst.data, form]);

  const save = useMutation({
    mutationFn: async (f: Form) => {
      if (!inst.data || !initial) throw new Error('not loaded');
      const patch: Partial<Instance> = changedPatch(f, initial, inst.data);
      if (picture?.kind === 'builtin') patch.icon = builtinIcon(picture.name);
      // Auch ohne Änderung: Rust sagt, ob es das Profil noch gibt und ob alles gilt.
      const saved = await updateInstance(id, patch);
      if (picture?.kind === 'own') await setProfilePicture(id, picture.data);
      return saved;
    },
    onSuccess: (i) => {
      qc.setQueryData(['instance', id], i);
      void qc.invalidateQueries({ queryKey: INSTANCES_KEY });
      // Was vorher scheiterte (ein fehlender Ordner, ein falsches Java), geht jetzt vielleicht.
      useGame.getState().clearError(id);
      notify(t('instanceSettings.saved'));
      onClose();
    },
  });
  const check = useMutation({ mutationFn: (p: string) => probeJava(p) });

  if (inst.error) return <Alert>{errText(inst.error)}</Alert>;
  if (!form) return <Waiting />;
  const set = (p: Partial<Form>) => setForm({ ...form, ...p });
  const range = memoryRange(mem.data?.totalMb ?? 0);
  const recommended = mem.data?.recommended ?? null;
  const dangerous = splitArgs(form.jvmText).filter(isDangerousArg);
  const versionIds = versions.data?.versions.map((v) => v.id) ?? [];
  if (!versionIds.includes(form.minecraft)) versionIds.unshift(form.minecraft);
  // Loader unberührt (Loader, Minecraft-Version und Loader-Version wie gespeichert): Er bleibt, auch
  // wenn seine Liste noch lädt, fehlt oder ihn nicht kennt. Sonst muss die gewählte Version in der Liste
  // für diese Minecraft-Version stehen (Vorgabe: neueste fertige); bis sie da ist, wartet das Speichern.
  const loaderList = withLoader ? (loaderVersions.data ?? []) : [];
  const sameBase = initial != null && form.loaderKind === initial.loaderKind && form.minecraft === initial.minecraft;
  const untouched = sameBase && form.loaderVersion === initial.loaderVersion;
  const chosenLoader = untouched || loaderList.some((v) => v.version === form.loaderVersion) ? form.loaderVersion : defaultLoaderVersion(loaderList);
  const loaderMissing = withLoader && loaderVersions.isSuccess && loaderList.length === 0;
  const loaderBlocked = withLoader && !untouched && chosenLoader === '';
  // Die gespeicherte Version bleibt wählbar, auch wenn die Liste sie nicht hat.
  const extra = [...new Set([chosenLoader, sameBase ? initial.loaderVersion : ''])].filter((v) => v !== '' && !loaderList.some((l) => l.version === v));
  const loaderOptions = [...extra.map((version) => ({ version, stable: isStableVersion(version) })), ...loaderList];
  const loaderName = LOADER_NAMES[form.loaderKind] ?? form.loaderKind;

  // Gefundene Java-Versionen stehen direkt zur Wahl, der Launcher kennt ihren Pfad.
  const javas = [...(java.data?.installed ?? []), ...(java.data?.detected ?? [])].filter((j, n, all) => all.findIndex((o) => o.path === j.path) === n);
  const knownJava = form.javaMode === 'custom' && javas.some((j) => j.path === form.javaPath);
  const ram = Math.min(form.maxMb, range.max);

  return (
    <>
      <form
        aria-label={t('instanceSettings.title')}
        className="grid grid-cols-1 gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (!loaderBlocked) save.mutate({ ...form, loaderVersion: chosenLoader });
        }}
      >
        <Labelled label={t('instances.name')}>{(fid) => <input id={fid} maxLength={64} value={form.name} onChange={(e) => set({ name: e.target.value })} className="dbl-input" />}</Labelled>
        <div className="dbl-label">
          <span>{t('picture.title')}</span>
          <PicturePicker value={picture ?? (profile ? builtinOf(profile) : null)} onChange={setPicture} current={profile && <Picture profile={profile} size={48} />} />
        </div>
        <GroupField value={form.group} onChange={(group) => set({ group })} groups={ownGroups(profiles).map((g) => g.name)} />

        {running && <p className="text-sm text-text-muted">{t('instanceSettings.running')}</p>}
        <fieldset disabled={running} className="grid grid-cols-1 min-w-0 gap-4 disabled:opacity-60">
          <div className="dbl-label">
            <label htmlFor={ramId}>{t('instanceSettings.memory')}</label>
            <div className="flex flex-wrap items-center gap-3">
              <input
                id={ramId}
                type="range"
                min={range.min}
                max={range.max}
                step={256}
                value={ram}
                onChange={(e) => set({ maxMb: Number(e.target.value) })}
                aria-valuetext={`${gb(form.maxMb, language)} GB`}
                className="dbl-ram"
                style={{ '--voll': `${((ram - range.min) / Math.max(1, range.max - range.min)) * 100}%` } as React.CSSProperties}
              />
              <span className="min-w-16 text-right tabular-nums">{gb(form.maxMb, language)} GB</span>
              {recommended && (
                <button type="button" onClick={() => set({ maxMb: recommended.maxMb })} className="dbl-link font-normal text-text-muted">
                  {t('instanceSettings.recommended', { gb: gb(recommended.maxMb, language) })}
                </button>
              )}
            </div>
            {mem.data && mem.data.totalMb > 0 && <p className="text-xs font-normal text-text-muted">{t('instanceSettings.memoryHint', { gb: gb(mem.data.totalMb, language) })}</p>}
          </div>

          <div className="grid gap-4 sm:grid-cols-2">
            <Labelled label={t('profiles.minecraft')}>
              {(fid) => (
                <Select id={fid} value={form.minecraft} onChange={(e) => set({ minecraft: e.target.value })}>
                  {versionIds.map((v) => (
                    <option key={v} value={v}>
                      {v}
                    </option>
                  ))}
                </Select>
              )}
            </Labelled>
            {editableLoader ? (
              <Labelled label={t('profiles.loader')}>
                {(fid) => (
                  <Select
                    id={fid}
                    value={form.loaderKind}
                    // Fabric und Quilt haben gleiche Nummern: Ein anderer Loader beginnt bei seiner neuesten
                    // fertigen Version, der gespeicherte bei der gespeicherten.
                    onChange={(e) => set({ loaderKind: e.target.value, loaderVersion: e.target.value === initial?.loaderKind ? initial.loaderVersion : '' })}
                  >
                    <option value="vanilla">{t('instances.loaderNone')}</option>
                    {LOADER_KINDS.map((k) => (
                      <option key={k} value={k}>
                        {LOADER_NAMES[k]}
                      </option>
                    ))}
                  </Select>
                )}
              </Labelled>
            ) : (
              <p className="self-end text-sm text-text-muted">
                {t('profiles.loader')}: {loaderName} {form.loaderVersion} · {t('instances.loaderLater')}
              </p>
            )}
            {withLoader && loaderOptions.length > 0 && (
              <Labelled label={t('instances.loaderVersion')}>
                {(fid) => (
                  <Select id={fid} value={chosenLoader} onChange={(e) => set({ loaderVersion: e.target.value })}>
                    {loaderOptions.map((v) => (
                      <option key={v.version} value={v.version}>
                        {v.stable ? v.version : `${v.version} (${t('instances.loaderBeta')})`}
                      </option>
                    ))}
                  </Select>
                )}
              </Labelled>
            )}
            {loaderMissing && <p className="text-sm text-text-muted sm:col-span-2">{t('instances.loaderMissing', { loader: loaderName, version: form.minecraft })}</p>}
            {withLoader && loaderVersions.error != null && (
              <div className="sm:col-span-2">
                <Alert>{errText(loaderVersions.error)}</Alert>
              </div>
            )}
          </div>
          {!sameBase && <p className="text-sm text-text-muted">{t('instanceSettings.backupHint')}</p>}

          <Labelled label={t('java.title')}>
            {(fid) => (
              <>
                <Select
                  id={fid}
                  value={form.javaMode === 'auto' ? 'auto' : knownJava ? form.javaPath : 'custom'}
                  onChange={(e) => {
                    check.reset();
                    const v = e.target.value;
                    set(v === 'auto' ? { javaMode: 'auto' } : v === 'custom' ? { javaMode: 'custom', javaPath: '' } : { javaMode: 'custom', javaPath: v });
                  }}
                >
                  <option value="auto">{t('instanceSettings.javaAuto')}</option>
                  {javas.map((j) => (
                    <option key={j.path} value={j.path}>
                      Java {j.major} ({'vendor' in j ? j.vendor || j.version : t(`java.source.${j.source}`)})
                    </option>
                  ))}
                  <option value="custom">{t('instanceSettings.javaCustom')}</option>
                </Select>
                {form.javaMode === 'custom' && !knownJava && (
                  <div className="flex flex-wrap items-center gap-2">
                    <input
                      aria-label={t('instanceSettings.javaPath')}
                      className="dbl-input min-w-48 flex-1"
                      value={form.javaPath}
                      placeholder={t('java.checkPlaceholder')}
                      onChange={(e) => {
                        check.reset();
                        set({ javaPath: e.target.value });
                      }}
                    />
                    <button
                      type="button"
                      className="dbl-btn dbl-btn--second"
                      onClick={async () => {
                        const p = await open({ multiple: false, directory: false });
                        if (typeof p === 'string') set({ javaPath: p });
                      }}
                    >
                      {t('instanceSettings.browse')}
                    </button>
                    <button type="button" className="dbl-btn dbl-btn--second" disabled={!form.javaPath.trim()} onClick={() => check.mutate(form.javaPath.trim())}>
                      {t('java.checkButton')}
                    </button>
                  </div>
                )}
                {check.data && <p className="text-xs font-normal text-success">{t('java.checkOk', { major: check.data.major, vendor: check.data.vendor || '?', arch: check.data.arch || '?' })}</p>}
                {check.error != null && <Alert>{errText(check.error)}</Alert>}
              </>
            )}
          </Labelled>

          <div className="grid gap-4 sm:grid-cols-2">
            <div className="dbl-label content-start">
              <label className="flex items-center gap-2">
                <input type="checkbox" checked={form.customResolution} onChange={(e) => set({ customResolution: e.target.checked })} />
                {t('instanceSettings.resolution')}
              </label>
              {form.customResolution && (
                <div className="flex flex-wrap items-center gap-2 font-normal">
                  <input aria-label={t('instanceSettings.width')} type="number" min={320} max={16384} className="dbl-input w-24" value={form.width} onChange={(e) => set({ width: Math.round(Number(e.target.value) || 0) })} />
                  <span className="text-text-muted">×</span>
                  <input aria-label={t('instanceSettings.height')} type="number" min={240} max={16384} className="dbl-input w-24" value={form.height} onChange={(e) => set({ height: Math.round(Number(e.target.value) || 0) })} />
                  <label className="flex items-center gap-2">
                    <input type="checkbox" checked={form.fullscreen} onChange={(e) => set({ fullscreen: e.target.checked })} />
                    {t('instanceSettings.fullscreen')}
                  </label>
                </div>
              )}
            </div>
            <Labelled label={t('instanceSettings.quickPlay')}>
              {(fid) => (
                <>
                  <Select id={fid} value={form.qpKind} onChange={(e) => set({ qpKind: e.target.value as Form['qpKind'] })}>
                    <option value="none">{t('instanceSettings.qpNone')}</option>
                    <option value="world">{t('instanceSettings.qpWorld')}</option>
                    <option value="server">{t('instanceSettings.qpServer')}</option>
                    <option value="realm">{t('instanceSettings.qpRealm')}</option>
                  </Select>
                  {form.qpKind !== 'none' && (
                    <input
                      aria-label={t('instanceSettings.qpValue')}
                      className="dbl-input"
                      value={form.qpValue}
                      placeholder={form.qpKind === 'server' ? 'play.example.net:25565' : ''}
                      onChange={(e) => set({ qpValue: e.target.value })}
                    />
                  )}
                </>
              )}
            </Labelled>
            <Labelled label={t('instanceSettings.account')}>
              {(fid) => (
                <Select id={fid} value={form.account} onChange={(e) => set({ account: e.target.value })}>
                  <option value="">{t('instanceSettings.accountActive')}</option>
                  {(accounts.data?.accounts ?? []).map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.name}
                    </option>
                  ))}
                </Select>
              )}
            </Labelled>
            <Labelled label={t('instanceSettings.behavior')}>
              {(fid) => (
                <Select id={fid} value={form.launchBehavior} onChange={(e) => set({ launchBehavior: e.target.value })}>
                  <option value="">{t('instanceSettings.behaviorGlobal')}</option>
                  <option value="keepOpen">{t('settings.behavior.keepOpen')}</option>
                  <option value="minimize">{t('settings.behavior.minimize')}</option>
                  <option value="tray">{t('settings.behavior.tray')}</option>
                </Select>
              )}
            </Labelled>
          </div>

          {withMenu.data && withMenu.data.length > 0 && (
            <GameMenuSwitch
              on={form.gameMenu}
              possible={MENU_LOADERS.includes(form.loaderKind) && withMenu.data.includes(form.minecraft)}
              versions={withMenu.data}
              onChange={(gameMenu) => set({ gameMenu })}
            />
          )}

          <details>
            <summary className="cursor-pointer text-sm font-semibold">{t('instanceSettings.advanced')}</summary>
            <div className="mt-3 grid grid-cols-1 gap-4">
              <Labelled label={t('instanceSettings.jvmArgs')}>
                {(fid) => <textarea id={fid} rows={2} spellCheck={false} className="dbl-input font-mono" value={form.jvmText} onChange={(e) => set({ jvmText: e.target.value })} />}
              </Labelled>
              {dangerous.length > 0 && <Alert>{t('instanceSettings.jvmDanger', { args: dangerous.join(' ') })}</Alert>}
              <Labelled label={t('instanceSettings.env')}>
                {(fid) => (
                  <textarea id={fid} rows={2} spellCheck={false} placeholder="KEY=VALUE" className="dbl-input font-mono" value={form.envText} onChange={(e) => set({ envText: e.target.value })} />
                )}
              </Labelled>
              <Labelled label={t('instanceSettings.linked')} hint={t('instanceSettings.linkedHint')}>
                {(fid) => (
                  <div className="flex flex-wrap items-center gap-2">
                    <input id={fid} className="dbl-input min-w-48 flex-1" value={form.linked} placeholder={t('instanceSettings.linkedNone')} onChange={(e) => set({ linked: e.target.value })} />
                    <button
                      type="button"
                      className="dbl-btn dbl-btn--second"
                      onClick={async () => {
                        const p = await open({ multiple: false, directory: true });
                        if (typeof p === 'string') set({ linked: p });
                      }}
                    >
                      {t('instanceSettings.browse')}
                    </button>
                  </div>
                )}
              </Labelled>
            </div>
          </details>
        </fieldset>

        <Commands id={id} running={running} onClose={onClose} />
        {save.error != null && <Alert>{errText(save.error)}</Alert>}
        <div className="dbl-foot">
          <button type="button" onClick={onClose} className="dbl-btn dbl-btn--second">
            {t('versions.cancel')}
          </button>
          <button type="submit" disabled={save.isPending || !form.name.trim() || loaderBlocked} className="dbl-btn dbl-btn--big">
            {t('instanceSettings.save')}
          </button>
        </div>
      </form>
    </>
  );
}

/** Was man mit dem ganzen Profil tun kann. Jeder Befehl meldet sich selbst, auch wenn das Fenster zu ist. */
function Commands({ id, running, onClose }: { id: string; running: boolean; onClose: () => void }) {
  const t = useT();
  const go = useNav((s) => s.go);
  const profile = useProfiles().data?.instances.find((p) => p.id === id);
  const { openFolder, copy, exportZip, shortcut, remove } = useProfileActions();
  const [asking, setAsking] = useState(false);
  if (!profile) return null;
  const item = (icon: IconName, label: string, run: () => void, disabled = false, bad = false) => (
    <button type="button" disabled={disabled} onClick={run} className={`dbl-btn dbl-btn--second justify-start ${bad ? 'dbl-btn--bad' : ''}`}>
      <Icon name={icon} size={13} />
      {label}
    </button>
  );
  if (asking) {
    return <ConfirmRemove name={profile.name} linked={profile.linked} onNo={() => setAsking(false)} onYes={() => void remove(profile)} />;
  }
  return (
    <div role="group" aria-label={t('instanceSettings.commands')} className="grid grid-cols-2 gap-x-2 gap-y-1 border-t border-border pt-4">
      {item('folder', t('instanceSettings.openFolder'), () => void openFolder(profile))}
      {item('page', t('instanceSettings.showLog'), () => {
        onClose();
        go('profile', { profile: id, tab: 'logs' });
      })}
      {item('link', t('instanceSettings.shortcut'), () => void shortcut(profile))}
      {item('copy', t('instanceSettings.duplicate'), () => void copy(profile), running)}
      {item('export', t('instanceSettings.export'), () => void exportZip(profile), running)}
      {item('trash', t('instances.delete'), () => setAsking(true), running, true)}
    </div>
  );
}

export function ConfirmRemove({ name, linked, onYes, onNo }: { name: string; linked?: boolean; onYes: () => void; onNo: () => void }) {
  const t = useT();
  return (
    <div role="alertdialog" aria-label={t('instances.delete')} className="flex flex-wrap items-center gap-2 border border-danger p-3 text-sm">
      <p className="min-w-56 flex-1">
        {t('instances.deleteConfirm', { name })}
        {linked && ` ${t('instances.deleteLinked')}`}
      </p>
      <button type="button" autoFocus data-focus onClick={onNo} className="dbl-btn dbl-btn--second">
        {t('versions.cancel')}
      </button>
      <button type="button" onClick={onYes} className="dbl-btn">
        {t('instances.deleteYes')}
      </button>
    </div>
  );
}
