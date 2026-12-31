// Settings of one instance: general, memory ("detect recommended"), Java, account, window,
// Quick Play, advanced (JVM arguments, environment), game folder, and actions (open folder,
// shortcut, duplicate, export). Rust checks every value again before saving.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { open, save } from '@tauri-apps/plugin-dialog';
import { useEffect, useId, useState } from 'react';
import { useT } from '../i18n';
import { listAccounts } from '../lib/accounts';
import { INSTANCES_KEY, LOADER_NAMES, STARTABLE_LOADERS, type LoaderKind } from '../lib/game';
import { nameLinks } from '../lib/importer';
import {
  createShortcut,
  duplicateInstance,
  exportInstance,
  formatEnv,
  getInstance,
  isDangerousArg,
  joinArgs,
  memoryRange,
  minFor,
  openInstanceFolder,
  parseEnv,
  splitArgs,
  systemMemory,
  updateInstance,
  type Instance,
  type LaunchBehaviorOverride,
  type QuickPlayTarget,
} from '../lib/instance';
import { probeJava } from '../lib/java';
import { defaultLoaderVersion, isStableVersion, listLoaderVersions, listVersions } from '../lib/versions';
import { useGame } from '../stores/game';
import { ACCOUNTS_KEY } from './AccountMenu';
import { useGameErrorText } from './gameText';
import { useMounted } from './useMounted';

interface Form {
  name: string;
  minecraft: string;
  /** `vanilla`, `fabric`, `quilt`; other loaders (imported) are shown but stay as they are. */
  loaderKind: string;
  loaderVersion: string;
  group: string;
  favorite: boolean;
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
    favorite: i.favorite,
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
    jvmText: joinArgs(i.jvmArgs),
    envText: formatEnv(i.env),
    linked: i.linkedGameDir ?? '',
  };
}

/** Only what differs from the form as it was loaded, so changes made elsewhere meanwhile
 * (favorite in the list, another window) are not overwritten, and unchanged JVM arguments
 * are never re-parsed. */
export function changedPatch(f: Form, initial: Form, original: Instance): Partial<Instance> {
  const now = toPatch(f, original) as Record<string, unknown>;
  const before = toPatch(initial, original) as Record<string, unknown>;
  const out: Record<string, unknown> = {};
  for (const k of Object.keys(now)) {
    if (JSON.stringify(now[k]) !== JSON.stringify(before[k])) out[k] = now[k];
  }
  return out as Partial<Instance>;
}

export function toPatch(f: Form, original: Instance): Partial<Instance> {
  let quickPlay: QuickPlayTarget | null = null;
  const v = f.qpValue.trim();
  if (f.qpKind === 'world' && v) quickPlay = { kind: 'world', name: v };
  if (f.qpKind === 'server' && v) quickPlay = { kind: 'server', address: v };
  if (f.qpKind === 'realm' && v) quickPlay = { kind: 'realm', id: v };
  return {
    name: f.name.trim(),
    // Vanilla, Fabric and Quilt can be chosen here; any other loader stays as it is.
    game: STARTABLE_LOADERS.includes(original.game.loader.kind)
      ? {
          minecraft: f.minecraft,
          loader: f.loaderKind === 'vanilla' ? { kind: 'vanilla' } : { kind: f.loaderKind, version: f.loaderVersion },
        }
      : { ...original.game, minecraft: f.minecraft },
    group: f.group.trim() || null,
    favorite: f.favorite,
    // An own minimum stays as long as it fits under the new maximum.
    memory: { minMb: original.memory.minMb <= f.maxMb ? original.memory.minMb : minFor(f.maxMb), maxMb: f.maxMb },
    java: f.javaMode === 'custom' && f.javaPath.trim() ? { mode: 'custom', path: f.javaPath.trim() } : { mode: 'auto' },
    account: f.account || null,
    resolution: f.customResolution ? { width: f.width, height: f.height, fullscreen: f.fullscreen } : null,
    launchBehavior: (f.launchBehavior || null) as LaunchBehaviorOverride,
    quickPlay,
    jvmArgs: splitArgs(f.jvmText),
    env: parseEnv(f.envText),
    linkedGameDir: f.linked.trim() || null,
  };
}

function Field({ label, children, id }: { label: string; children: React.ReactNode; id: string }) {
  return (
    <div className="flex flex-col gap-1 text-sm">
      <label htmlFor={id} className="text-text">
        {label}
      </label>
      {children}
    </div>
  );
}

const input = 'rounded-dbl border border-border bg-bg px-3 py-2 text-text';

export function InstanceSettings({ id, onClose }: { id: string; onClose: () => void }) {
  const t = useT();
  const qc = useQueryClient();
  const errText = useGameErrorText();
  const ids = {
    name: useId(),
    version: useId(),
    loader: useId(),
    loaderVersion: useId(),
    group: useId(),
    ram: useId(),
    java: useId(),
    account: useId(),
    behavior: useId(),
    qp: useId(),
    qpValue: useId(),
    jvm: useId(),
    env: useId(),
    linked: useId(),
    w: useId(),
    h: useId(),
  };
  const inst = useQuery({ queryKey: ['instance', id], queryFn: () => getInstance(id) });
  const mem = useQuery({ queryKey: ['system-memory'], queryFn: systemMemory, staleTime: Infinity });
  const versions = useQuery({ queryKey: ['versions', false, false], queryFn: () => listVersions(false, false), staleTime: 10 * 60 * 1000 });
  const accounts = useQuery({ queryKey: ACCOUNTS_KEY, queryFn: listAccounts });
  const [form, setForm] = useState<Form | null>(null);
  const editableLoader = inst.data != null && STARTABLE_LOADERS.includes(inst.data.game.loader.kind);
  const withLoader = editableLoader && form != null && form.loaderKind !== 'vanilla';
  const loaderVersions = useQuery({
    queryKey: ['loaderVersions', form?.loaderKind, form?.minecraft],
    queryFn: () => listLoaderVersions(form?.loaderKind as LoaderKind, form?.minecraft ?? ''),
    enabled: withLoader,
    staleTime: 10 * 60 * 1000,
  });
  const [initial, setInitial] = useState<Form | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  useEffect(() => {
    if (inst.data && !form) {
      setForm(toForm(inst.data));
      setInitial(toForm(inst.data));
    }
  }, [inst.data, form]);

  const saveM = useMutation({
    mutationFn: (f: Form) => {
      if (!inst.data || !initial) throw new Error('not loaded');
      return updateInstance(id, changedPatch(f, initial, inst.data));
    },
    onMutate: () => {
      setNotice(null);
      // Only an old error: a copy that is still running keeps the buttons locked.
      if (action.isError) action.reset();
    },
    onSuccess: (i) => {
      qc.setQueryData(['instance', id], i);
      // The saved state is the new starting point.
      setForm(toForm(i));
      setInitial(toForm(i));
      void qc.invalidateQueries({ queryKey: INSTANCES_KEY });
      // What failed before (a missing folder, a wrong Java) may work now.
      useGame.getState().clearError(id);
      setNotice(t('instanceSettings.saved'));
    },
  });
  const check = useMutation({ mutationFn: (p: string) => probeJava(p) });
  // Files are being copied: can take minutes, and nothing else would show that it goes on.
  const [copying, setCopying] = useState(false);
  const mounted = useMounted();
  const linkNotes = (name: string, links: string[]) => (links.length > 0 ? [t('import.links', { name, links: nameLinks(links) })] : []);
  const action = useMutation({
    mutationFn: async (kind: 'folder' | 'shortcut' | 'duplicate' | 'export') => {
      if (kind === 'folder') {
        await openInstanceFolder(id);
        return null;
      }
      if (kind === 'shortcut') return t('instanceSettings.shortcutDone', { path: await createShortcut(id) });
      if (kind === 'duplicate') {
        setCopying(true);
        const { name, links } = await duplicateInstance(id);
        void qc.invalidateQueries({ queryKey: INSTANCES_KEY });
        const shared = inst.data?.linkedGameDir ? [t('instanceSettings.duplicatedLinked')] : [];
        return [t('instanceSettings.duplicated', { name }), ...shared, ...linkNotes(name, links)].join('\n');
      }
      const fileName = (form?.name ?? 'instanz').replace(/[^\p{L}\p{N} _-]/gu, '_').trim() || 'instanz';
      const path = await save({ defaultPath: `${fileName}.zip`, filters: [{ name: 'Zip', extensions: ['zip'] }] });
      if (!path) return null;
      setCopying(true);
      const zip = await exportInstance(id, path);
      return [t('instanceSettings.exported', { path: zip.path }), ...linkNotes(inst.data?.name ?? '', zip.links)].join('\n');
    },
    onMutate: () => {
      setNotice(null);
      if (saveM.isError) saveM.reset();
    },
    onSuccess: (msg) => setNotice(msg),
    // Closed meanwhile: nobody may take a backup for saved that is not there.
    onError: (e) => {
      if (!mounted.current) useGame.getState().showError(id, e);
    },
    onSettled: () => setCopying(false),
  });

  if (inst.error) {
    return (
      <p role="alert" className="text-sm text-danger">
        {errText(inst.error)}
      </p>
    );
  }
  if (!form) return <p className="text-sm text-text-muted">…</p>;
  const set = (p: Partial<Form>) => {
    setNotice(null);
    setForm({ ...form, ...p });
  };
  const range = memoryRange(mem.data?.totalMb ?? 0);
  const recommended = mem.data?.recommended ?? null;
  const dangerous = splitArgs(form.jvmText).filter(isDangerousArg);
  const versionIds = versions.data?.versions.map((v) => v.id) ?? [];
  if (!versionIds.includes(form.minecraft)) versionIds.unshift(form.minecraft);
  // Loader untouched (same loader, Minecraft version and loader version as saved): it stays as
  // it is, even while the list loads, fails or does not contain it. Otherwise the chosen
  // version must be in the loaded list for this Minecraft version (default: newest stable);
  // until the list is there, saving waits.
  const loaderList = withLoader ? (loaderVersions.data ?? []) : [];
  const untouched =
    initial != null &&
    form.loaderKind === initial.loaderKind &&
    form.minecraft === initial.minecraft &&
    form.loaderVersion === initial.loaderVersion;
  const chosenLoader = untouched
    ? form.loaderVersion
    : loaderList.some((v) => v.version === form.loaderVersion)
      ? form.loaderVersion
      : defaultLoaderVersion(loaderList);
  const loaderMissing = withLoader && loaderVersions.isSuccess && loaderList.length === 0;
  const loaderBlocked = withLoader && !untouched && chosenLoader === '';
  // The saved version stays selectable (while loader and Minecraft version are the saved ones)
  // even if the list does not have it.
  const sameBase = initial != null && form.loaderKind === initial.loaderKind && form.minecraft === initial.minecraft;
  const extra = [...new Set([chosenLoader, sameBase ? (initial?.loaderVersion ?? '') : ''])].filter(
    (v) => v !== '' && !loaderList.some((l) => l.version === v),
  );
  const loaderOptions = [...extra.map((version) => ({ version, stable: isStableVersion(version) })), ...loaderList];

  return (
    <form
      aria-label={t('instanceSettings.title')}
      className="flex flex-col gap-5 rounded-dbl border border-border bg-surface p-4"
      onSubmit={(e) => {
        e.preventDefault();
        if (!loaderBlocked) saveM.mutate({ ...form, loaderVersion: chosenLoader });
      }}
    >
      <div className="grid gap-4 sm:grid-cols-2">
        <Field label={t('instances.name')} id={ids.name}>
          <input id={ids.name} className={input} maxLength={64} value={form.name} onChange={(e) => set({ name: e.target.value })} />
        </Field>
        <Field label={t('instances.version')} id={ids.version}>
          <select id={ids.version} className={input} value={form.minecraft} onChange={(e) => set({ minecraft: e.target.value })}>
            {versionIds.map((v) => (
              <option key={v} value={v}>
                {v}
              </option>
            ))}
          </select>
        </Field>
        {editableLoader ? (
          <Field label={t('instances.loader')} id={ids.loader}>
            <select
              id={ids.loader}
              className={input}
              value={form.loaderKind}
              // Fabric and Quilt share version numbers: another loader starts from its newest
              // stable version, the saved loader from the saved one.
              onChange={(e) =>
                set({ loaderKind: e.target.value, loaderVersion: e.target.value === initial?.loaderKind ? initial.loaderVersion : '' })
              }
            >
              <option value="vanilla">{t('instances.loaderNone')}</option>
              <option value="fabric">Fabric</option>
              <option value="quilt">Quilt</option>
            </select>
          </Field>
        ) : (
          <p className="self-end text-sm text-text-muted">
            {t('instances.loader')}: {LOADER_NAMES[form.loaderKind] ?? form.loaderKind} {form.loaderVersion} · {t('instances.loaderLater')}
          </p>
        )}
        {withLoader && loaderOptions.length > 0 && (
          <Field label={t('instances.loaderVersion')} id={ids.loaderVersion}>
            <select id={ids.loaderVersion} className={input} value={chosenLoader} onChange={(e) => set({ loaderVersion: e.target.value })}>
              {loaderOptions.map((v) => (
                <option key={v.version} value={v.version}>
                  {v.stable ? v.version : `${v.version} (${t('instances.loaderBeta')})`}
                </option>
              ))}
            </select>
          </Field>
        )}
        {loaderMissing && (
          <p className="text-sm text-text-muted sm:col-span-2">
            {t('instances.loaderMissing', { loader: LOADER_NAMES[form.loaderKind] ?? form.loaderKind, version: form.minecraft })}
          </p>
        )}
        {withLoader && loaderVersions.error != null && (
          <p role="alert" className="text-sm text-danger sm:col-span-2">
            {errText(loaderVersions.error)}
          </p>
        )}
        <Field label={t('instanceSettings.group')} id={ids.group}>
          <input id={ids.group} className={input} maxLength={32} value={form.group} onChange={(e) => set({ group: e.target.value })} />
        </Field>
        <label className="flex items-center gap-2 self-end text-sm text-text">
          <input type="checkbox" checked={form.favorite} onChange={(e) => set({ favorite: e.target.checked })} />
          {t('instanceSettings.favorite')}
        </label>
      </div>

      <Field label={t('instanceSettings.memory', { mb: form.maxMb })} id={ids.ram}>
        <div className="flex flex-wrap items-center gap-3">
          <input
            id={ids.ram}
            type="range"
            min={range.min}
            max={range.max}
            step={256}
            value={Math.min(form.maxMb, range.max)}
            onChange={(e) => set({ maxMb: Number(e.target.value) })}
            className="flex-1"
          />
          <span className="tabular-nums text-text">{(form.maxMb / 1024).toFixed(1)} GB</span>
          {recommended && (
            <button type="button" onClick={() => set({ maxMb: recommended.maxMb })} className="text-text-muted underline">
              {t('instanceSettings.recommended', { gb: (recommended.maxMb / 1024).toFixed(1) })}
            </button>
          )}
        </div>
        {mem.data && mem.data.totalMb > 0 && (
          <p className="text-xs text-text-muted">{t('instanceSettings.memoryHint', { gb: (mem.data.totalMb / 1024).toFixed(1) })}</p>
        )}
      </Field>

      <div className="grid gap-4 sm:grid-cols-2">
        <Field label={t('java.title')} id={ids.java}>
          <select id={ids.java} className={input} value={form.javaMode} onChange={(e) => set({ javaMode: e.target.value as Form['javaMode'] })}>
            <option value="auto">{t('instanceSettings.javaAuto')}</option>
            <option value="custom">{t('instanceSettings.javaCustom')}</option>
          </select>
          {form.javaMode === 'custom' && (
            <div className="flex flex-wrap gap-2">
              <input
                aria-label={t('instanceSettings.javaPath')}
                className={`${input} min-w-48 flex-1`}
                value={form.javaPath}
                placeholder={t('java.checkPlaceholder')}
                onChange={(e) => {
                  check.reset();
                  set({ javaPath: e.target.value });
                }}
              />
              <button
                type="button"
                className="text-text-muted underline"
                onClick={async () => {
                  const p = await open({ multiple: false, directory: false });
                  if (typeof p === 'string') set({ javaPath: p });
                }}
              >
                {t('instanceSettings.browse')}
              </button>
              <button type="button" className="text-text-muted underline" disabled={!form.javaPath.trim()} onClick={() => check.mutate(form.javaPath.trim())}>
                {t('java.checkButton')}
              </button>
            </div>
          )}
          {check.data && <p className="text-xs text-success">{t('java.checkOk', { major: check.data.major, vendor: check.data.vendor || '?', arch: check.data.arch || '?' })}</p>}
          {check.error != null && <p className="text-xs text-danger">{errText(check.error)}</p>}
        </Field>
        <Field label={t('instanceSettings.account')} id={ids.account}>
          <select id={ids.account} className={input} value={form.account} onChange={(e) => set({ account: e.target.value })}>
            <option value="">{t('instanceSettings.accountActive')}</option>
            {(accounts.data?.accounts ?? []).map((a) => (
              <option key={a.id} value={a.id}>
                {a.name}
              </option>
            ))}
          </select>
        </Field>
      </div>

      <div className="flex flex-col gap-2 text-sm">
        <label className="flex items-center gap-2 text-text">
          <input type="checkbox" checked={form.customResolution} onChange={(e) => set({ customResolution: e.target.checked })} />
          {t('instanceSettings.resolution')}
        </label>
        {form.customResolution && (
          <div className="flex flex-wrap items-center gap-2">
            <input aria-label={t('instanceSettings.width')} id={ids.w} type="number" min={320} max={16384} className={`${input} w-24`} value={form.width} onChange={(e) => set({ width: Math.round(Number(e.target.value) || 0) })} />
            <span className="text-text-muted">×</span>
            <input aria-label={t('instanceSettings.height')} id={ids.h} type="number" min={240} max={16384} className={`${input} w-24`} value={form.height} onChange={(e) => set({ height: Math.round(Number(e.target.value) || 0) })} />
            <label className="flex items-center gap-2 text-text">
              <input type="checkbox" checked={form.fullscreen} onChange={(e) => set({ fullscreen: e.target.checked })} />
              {t('instanceSettings.fullscreen')}
            </label>
          </div>
        )}
      </div>

      <div className="grid gap-4 sm:grid-cols-2">
        <Field label={t('settings.launchBehavior')} id={ids.behavior}>
          <select id={ids.behavior} className={input} value={form.launchBehavior} onChange={(e) => set({ launchBehavior: e.target.value })}>
            <option value="">{t('instanceSettings.behaviorGlobal')}</option>
            <option value="keepOpen">{t('settings.behavior.keepOpen')}</option>
            <option value="minimize">{t('settings.behavior.minimize')}</option>
            <option value="tray">{t('settings.behavior.tray')}</option>
          </select>
        </Field>
        <Field label={t('instanceSettings.quickPlay')} id={ids.qp}>
          <div className="flex flex-wrap gap-2">
            <select id={ids.qp} className={input} value={form.qpKind} onChange={(e) => set({ qpKind: e.target.value as Form['qpKind'] })}>
              <option value="none">{t('instanceSettings.qpNone')}</option>
              <option value="world">{t('instanceSettings.qpWorld')}</option>
              <option value="server">{t('instanceSettings.qpServer')}</option>
              <option value="realm">{t('instanceSettings.qpRealm')}</option>
            </select>
            {form.qpKind !== 'none' && (
              <input
                aria-label={t('instanceSettings.qpValue')}
                id={ids.qpValue}
                className={`${input} min-w-40 flex-1`}
                value={form.qpValue}
                placeholder={form.qpKind === 'server' ? 'play.example.net:25565' : ''}
                onChange={(e) => set({ qpValue: e.target.value })}
              />
            )}
          </div>
        </Field>
      </div>

      <details className="flex flex-col gap-3 text-sm">
        <summary className="cursor-pointer text-text">{t('instanceSettings.advanced')}</summary>
        <div className="mt-3 flex flex-col gap-3">
          <Field label={t('instanceSettings.jvmArgs')} id={ids.jvm}>
            <textarea id={ids.jvm} rows={2} spellCheck={false} className={`${input} font-mono text-xs`} value={form.jvmText} onChange={(e) => set({ jvmText: e.target.value })} />
          </Field>
          {dangerous.length > 0 && (
            <p role="alert" className="text-xs text-danger">
              {t('instanceSettings.jvmDanger', { args: dangerous.join(' ') })}
            </p>
          )}
          <Field label={t('instanceSettings.env')} id={ids.env}>
            <textarea id={ids.env} rows={2} spellCheck={false} placeholder="KEY=VALUE" className={`${input} font-mono text-xs`} value={form.envText} onChange={(e) => set({ envText: e.target.value })} />
          </Field>
          <Field label={t('instanceSettings.linked')} id={ids.linked}>
            <div className="flex flex-wrap gap-2">
              <input id={ids.linked} className={`${input} min-w-48 flex-1`} value={form.linked} placeholder={t('instanceSettings.linkedNone')} onChange={(e) => set({ linked: e.target.value })} />
              <button
                type="button"
                className="text-text-muted underline"
                onClick={async () => {
                  const p = await open({ multiple: false, directory: true });
                  if (typeof p === 'string') set({ linked: p });
                }}
              >
                {t('instanceSettings.browse')}
              </button>
            </div>
            <p className="text-xs text-text-muted">{t('instanceSettings.linkedHint')}</p>
          </Field>
        </div>
      </details>

      <div className="flex flex-wrap items-center gap-3">
        <button type="submit" disabled={saveM.isPending || !form.name.trim() || loaderBlocked} className="rounded-dbl bg-primary px-4 py-2 text-primary-text hover:bg-primary-hover disabled:opacity-50">
          {t('instanceSettings.save')}
        </button>
        <button type="button" onClick={onClose} className="text-text-muted underline">
          {t('instanceSettings.close')}
        </button>
        {/* Their own row if they do not all fit next to the two above. */}
        <div className="ml-auto flex flex-wrap gap-3">
          {(
            [
              ['folder', 'instanceSettings.openFolder'],
              ['shortcut', 'instanceSettings.shortcut'],
              ['duplicate', 'instanceSettings.duplicate'],
              ['export', 'instanceSettings.export'],
            ] as const
          ).map(([kind, label]) => (
            <button
              key={kind}
              type="button"
              disabled={action.isPending}
              onClick={() => action.mutate(kind)}
              className="text-sm text-text-muted underline disabled:cursor-wait disabled:opacity-50"
            >
              {t(label)}
            </button>
          ))}
        </div>
      </div>
      {copying && (
        <p role="status" className="text-sm text-text-muted">
          {t('instanceSettings.copying')}
        </p>
      )}
      {notice && (
        <p role="status" className="whitespace-pre-line text-sm text-success">
          {notice}
        </p>
      )}
      {(saveM.error ?? action.error) != null && (
        <p role="alert" className="text-sm text-danger">
          {errText(saveM.error ?? action.error)}
        </p>
      )}
    </form>
  );
}
