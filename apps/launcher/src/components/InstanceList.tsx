// Instances: create (version and mod loader are installed right away), play/stop, delete (to the trash).
// Detailed settings (RAM, JVM arguments, account …) come with the instance module.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState } from 'react';
import { useT } from '../i18n';
import { isCommandError } from '../lib/accounts';
import {
  canStart,
  createInstance,
  deleteInstance,
  INSTANCES_KEY,
  listInstances,
  LOADER_NAMES,
  REPAIRABLE,
  type InstanceView,
  type LoaderKind,
} from '../lib/game';
import { isTauri } from '../lib/tauri';
import { defaultLoaderVersion, listLoaderVersions, listVersions } from '../lib/versions';
import { useDownloads } from '../stores/downloads';
import { useGame } from '../stores/game';
import { useImporter } from '../stores/importer';
import { DownloadStatus } from './DownloadStatus';
import { useGameErrorText } from './gameText';
import { ImportLaunchers } from './ImportLaunchers';
import { useMounted } from './useMounted';
import { InstanceSettings } from './InstanceSettings';
import { usePlay } from './usePlay';
import { importInstance } from '../lib/instance';
import { open } from '@tauri-apps/plugin-dialog';

type LoaderChoice = 'vanilla' | LoaderKind;

function CreateForm() {
  const t = useT();
  const nameId = useId();
  const versionId = useId();
  const loaderId = useId();
  const loaderVersionId = useId();
  const qc = useQueryClient();
  const dl = useDownloads();
  const [name, setName] = useState('');
  const [version, setVersion] = useState('');
  const [loader, setLoader] = useState<LoaderChoice>('vanilla');
  const [loaderVersion, setLoaderVersion] = useState('');
  const versions = useQuery({ queryKey: ['versions', false, false], queryFn: () => listVersions(false, false), staleTime: 10 * 60 * 1000 });
  const list = versions.data?.versions ?? [];
  const chosen = list.some((v) => v.id === version) ? version : (versions.data?.latestRelease ?? '');
  const withLoader = loader !== 'vanilla';
  const loaderVersions = useQuery({
    queryKey: ['loaderVersions', loader, chosen],
    queryFn: () => listLoaderVersions(loader as LoaderKind, chosen),
    enabled: withLoader && chosen !== '',
    staleTime: 10 * 60 * 1000,
  });
  const loaderList = withLoader ? (loaderVersions.data ?? []) : [];
  const chosenLoader = loaderList.some((v) => v.version === loaderVersion) ? loaderVersion : defaultLoaderVersion(loaderList);
  const loaderMissing = withLoader && loaderVersions.isSuccess && loaderList.length === 0;
  const ready = chosen !== '' && (!withLoader || chosenLoader !== '');
  const defaultName = withLoader ? `${LOADER_NAMES[loader]} ${chosen}` : `Minecraft ${chosen}`;
  const errText = useGameErrorText();
  const create = useMutation({
    mutationFn: () =>
      createInstance(name.trim() || defaultName, chosen, withLoader ? { kind: loader, version: chosenLoader } : undefined),
    onSuccess: async (inst) => {
      setName('');
      await qc.invalidateQueries({ queryKey: INSTANCES_KEY });
      // Its row shows the progress and may be far down the page.
      useGame.setState({ reveal: inst.id });
      // Load the game files (and the loader) right away; skips what is there already. While
      // something else loads, "Play" does it later.
      void dl.startInstance(inst.id, inst.name);
    },
  });
  const select = 'rounded-dbl border border-border bg-bg px-3 py-2 text-text';

  return (
    <form
      className="flex flex-wrap items-end gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        if (ready) create.mutate();
      }}
    >
      <label htmlFor={nameId} className="flex flex-col gap-1 text-sm text-text">
        {t('instances.name')}
        <input
          id={nameId}
          value={name}
          maxLength={64}
          placeholder={chosen ? defaultName : ''}
          onChange={(e) => setName(e.target.value)}
          className="w-56 rounded-dbl border border-border bg-bg px-3 py-2 text-text"
        />
      </label>
      <label htmlFor={versionId} className="flex flex-col gap-1 text-sm text-text">
        {t('instances.version')}
        <select id={versionId} value={chosen} onChange={(e) => setVersion(e.target.value)} className={`w-40 ${select}`}>
          {list.map((v) => (
            <option key={v.id} value={v.id}>
              {v.id}
            </option>
          ))}
        </select>
      </label>
      <label htmlFor={loaderId} className="flex flex-col gap-1 text-sm text-text">
        {t('instances.loader')}
        <select
          id={loaderId}
          value={loader}
          // Fabric and Quilt share version numbers: a new loader starts from its newest stable one.
          onChange={(e) => {
            setLoader(e.target.value as LoaderChoice);
            setLoaderVersion('');
          }}
          className={`w-40 ${select}`}
        >
          <option value="vanilla">{t('instances.loaderNone')}</option>
          <option value="fabric">Fabric</option>
          <option value="quilt">Quilt</option>
        </select>
      </label>
      {withLoader && loaderList.length > 0 && (
        <label htmlFor={loaderVersionId} className="flex flex-col gap-1 text-sm text-text">
          {t('instances.loaderVersion')}
          <select id={loaderVersionId} value={chosenLoader} onChange={(e) => setLoaderVersion(e.target.value)} className={`w-48 ${select}`}>
            {loaderList.map((v) => (
              <option key={v.version} value={v.version}>
                {v.stable ? v.version : `${v.version} (${t('instances.loaderBeta')})`}
              </option>
            ))}
          </select>
        </label>
      )}
      <button
        type="submit"
        disabled={!ready || create.isPending}
        className="rounded-dbl bg-primary px-4 py-2 text-primary-text hover:bg-primary-hover disabled:cursor-not-allowed disabled:opacity-50"
      >
        {t(create.isPending ? 'instances.creating' : 'instances.create')}
      </button>
      {/* Whenever the button is off, a line tells why. */}
      {!versions.data && versions.isFetching && (
        <p role="status" className="w-full text-sm text-text-muted">
          {t('versions.loading')}
        </p>
      )}
      {!versions.data && !versions.isFetching && versions.error != null && (
        <p role="alert" className="w-full text-sm text-danger">
          {errText(versions.error)}{' '}
          <button type="button" onClick={() => void versions.refetch()} className="underline">
            {t('login.retry')}
          </button>
        </p>
      )}
      {withLoader && loaderVersions.isLoading && <p className="w-full text-sm text-text-muted">{t('instances.loaderLoading')}</p>}
      {loaderMissing && (
        <p className="w-full text-sm text-text-muted">{t('instances.loaderMissing', { loader: LOADER_NAMES[loader] ?? loader, version: chosen })}</p>
      )}
      {withLoader && loaderVersions.error != null && (
        <p role="alert" className="w-full text-sm text-danger">
          {errText(loaderVersions.error)}
        </p>
      )}
      {create.error != null && (
        <p role="alert" className="w-full text-sm text-danger">
          {errText(create.error)}
        </p>
      )}
    </form>
  );
}

function Row({ inst }: { inst: InstanceView }) {
  const t = useT();
  const qc = useQueryClient();
  const game = useGame();
  const slot = game.slots[inst.id];
  const status = slot?.status ?? (inst.running ? 'running' : 'idle');
  const { label, disabled, hint, onPlay } = usePlay(inst, status);
  const dl = useDownloads();
  const errText = useGameErrorText();
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [editing, setEditing] = useState(false);
  const remove = useMutation({
    mutationFn: () => deleteInstance(inst.id),
    onSuccess: () => {
      if (dl.running && dl.instance === inst.id) dl.cancel();
      return qc.invalidateQueries({ queryKey: INSTANCES_KEY });
    },
  });
  const notInstalled = isCommandError(slot?.error) && REPAIRABLE.includes(slot.error.code);
  // A start from the tray failed: its reason is in this row, maybe far down the page.
  const box = useRef<HTMLLIElement>(null);
  const reveal = game.reveal === inst.id;
  useEffect(() => {
    if (!reveal) return;
    box.current?.scrollIntoView({ block: 'nearest' });
    useGame.setState({ reveal: null });
  }, [reveal]);

  return (
    <li ref={box} className="flex flex-col gap-2 rounded-dbl border border-border bg-bg p-4">
      <div className="flex flex-wrap items-center gap-3">
        <button type="button" onClick={() => game.select(inst.id)} className="flex-1 text-left">
          <span className="block font-semibold text-text">
            {inst.favorite && <span aria-label={t('instanceSettings.favorite')}>★ </span>}
            {inst.name}
          </span>
          <span className="block text-xs text-text-muted">
            {inst.minecraft}
            {inst.loader !== 'vanilla' && ` · ${LOADER_NAMES[inst.loader] ?? inst.loader} ${inst.loaderVersion ?? ''}`.trimEnd()}
            {inst.playtimeSecs > 0 && ` · ${t('instances.playtime', { hours: (inst.playtimeSecs / 3600).toFixed(1) })}`}
            {inst.linked && ` · ${t('instances.linked')}`}
          </span>
        </button>
        {status === 'running' ? (
          <button type="button" onClick={() => game.stop(inst.id)} className="rounded-dbl border border-border px-4 py-2 text-text hover:border-danger">
            {t('instances.stop')}
          </button>
        ) : (
          <button
            type="button"
            disabled={disabled}
            onClick={onPlay}
            className="rounded-dbl bg-primary px-4 py-2 text-primary-text hover:bg-primary-hover disabled:cursor-wait disabled:opacity-60"
          >
            {label}
          </button>
        )}
        {(status === 'preparing' || status === 'java') && (
          <button type="button" onClick={() => game.stop(inst.id)} className="text-sm text-text-muted underline">
            {t('versions.cancel')}
          </button>
        )}
        {status === 'idle' && !confirmDelete && (
          <>
            <button type="button" aria-expanded={editing} onClick={() => setEditing(!editing)} className="text-sm text-text-muted underline">
              {t('instanceSettings.title')}
            </button>
            <button type="button" onClick={() => setConfirmDelete(true)} className="text-sm text-text-muted underline">
              {t('instances.delete')}
            </button>
          </>
        )}
      </div>
      {hint && <p className="text-xs text-text-muted">{hint}</p>}
      {dl.instance === inst.id && status === 'idle' && <DownloadStatus />}
      {editing && status === 'idle' && <InstanceSettings id={inst.id} onClose={() => setEditing(false)} />}
      {confirmDelete && (
        <div className="flex flex-wrap items-center gap-3 text-sm" role="alertdialog" aria-label={t('instances.delete')}>
          <span className="text-text">
            {t('instances.deleteConfirm', { name: inst.name })}
            {inst.linked && ` ${t('instances.deleteLinked')}`}
          </span>
          <button type="button" onClick={() => remove.mutate()} className="rounded-dbl bg-danger px-3 py-1 text-primary-text">
            {t('instances.deleteYes')}
          </button>
          <button type="button" onClick={() => setConfirmDelete(false)} className="text-text-muted underline">
            {t('versions.cancel')}
          </button>
        </div>
      )}
      {slot?.error != null && status === 'idle' && (
        <p role="alert" className="text-sm text-danger">
          {errText(slot.error)}{' '}
          {notInstalled && (
            <button type="button" disabled={dl.running} onClick={() => void dl.startInstance(inst.id, inst.name)} className="underline">
              {t('versions.install')}
            </button>
          )}
        </p>
      )}
      {remove.error != null && (
        <p role="alert" className="text-sm text-danger">
          {errText(remove.error)}
        </p>
      )}
    </li>
  );
}

/** Favorites first, then the order from Rust (last played); grouped by "group". */
export function groupInstances(list: InstanceView[]): { group: string | null; items: InstanceView[] }[] {
  const sorted = [...list].sort((a, b) => Number(b.favorite) - Number(a.favorite));
  const groups = new Map<string | null, InstanceView[]>();
  for (const i of sorted) {
    const g = i.group ?? null;
    groups.set(g, [...(groups.get(g) ?? []), i]);
  }
  // Without a group first, then the groups by name.
  return [...groups.entries()]
    .sort(([a], [b]) => (a === null ? -1 : b === null ? 1 : a.localeCompare(b)))
    .map(([group, items]) => ({ group, items }));
}

function ImportButton() {
  const t = useT();
  const qc = useQueryClient();
  const dl = useDownloads();
  const errText = useGameErrorText();
  // A file is chosen: a large one takes a while.
  const [reading, setReading] = useState(false);
  const mounted = useMounted();
  const m = useMutation({
    mutationFn: async () => {
      const p = await open({ multiple: false, directory: false, filters: [{ name: 'Zip', extensions: ['zip'] }] });
      if (typeof p !== 'string') return null;
      setReading(true);
      return importInstance(p);
    },
    onSuccess: async (inst) => {
      await qc.invalidateQueries({ queryKey: INSTANCES_KEY });
      // The zip only has the player's files; the game itself is loaded like for a new instance.
      if (inst && canStart(inst)) void dl.startInstance(inst.id, inst.name);
    },
    onError: (e) => {
      if (!mounted.current) useGame.getState().showError(null, e);
    },
    onSettled: () => setReading(false),
  });
  // Under the title and both buttons, whichever of them comes first here.
  const line = 'order-last basis-full text-sm';
  return (
    <>
      <button type="button" disabled={m.isPending} onClick={() => m.mutate()} className="text-sm text-text-muted underline">
        {t('instances.import')}
      </button>
      {reading && (
        <p role="status" className={`${line} text-text-muted`}>
          {t('instanceSettings.copying')}
        </p>
      )}
      {m.data && (
        <p role="status" className={`${line} text-success`}>
          {t('instances.imported', { name: m.data.name })}
        </p>
      )}
      {m.error != null && (
        <p role="alert" className={`${line} text-danger`}>
          {errText(m.error)}
        </p>
      )}
    </>
  );
}

/** An error without a row in the list, e.g. from a shortcut to a deleted instance. */
function Problem() {
  const t = useT();
  const errText = useGameErrorText();
  const problem = useGame((s) => s.problem);
  if (problem == null) return null;
  return (
    <p role="alert" className="text-sm text-danger">
      {errText(problem)}{' '}
      <button type="button" onClick={() => useGame.setState({ problem: null })} className="underline">
        {t('instanceSettings.close')}
      </button>
    </p>
  );
}

export function InstanceList() {
  const t = useT();
  const list = useQuery({ queryKey: INSTANCES_KEY, queryFn: listInstances, enabled: isTauri() });
  const [importing, setImporting] = useState(false);
  const imp = useImporter();
  // An import goes on while another page is open: its progress and result are here again afterwards.
  const importShown = importing || imp.running || imp.result != null || imp.error != null;
  if (!isTauri()) return <p className="text-text-muted">{t('instances.desktopOnly')}</p>;
  const instances = list.data?.instances ?? [];

  return (
    <section className="flex max-w-3xl flex-col gap-4 rounded-dbl border border-border bg-surface p-6" aria-label={t('instances.title')}>
      <div className="flex flex-wrap items-center gap-3">
        <h2 className="font-pixel flex-1 text-lg text-text">{t('instances.title')}</h2>
        <ImportButton />
        <button
          type="button"
          aria-expanded={importShown}
          disabled={imp.running}
          onClick={() => {
            setImporting(!importShown);
            useImporter.setState({ result: null, error: null });
          }}
          className="text-sm text-text-muted underline"
        >
          {t('import.open')}
        </button>
      </div>
      <Problem />
      {importShown && <ImportLaunchers instances={instances} />}
      <CreateForm />
      {list.data && instances.length === 0 && <p className="text-sm text-text-muted">{t('instances.empty')}</p>}
      {(list.data?.broken ?? 0) > 0 && <p className="text-sm text-text-muted">{t('instances.broken', { count: list.data?.broken ?? 0 })}</p>}
      {groupInstances(instances).map(({ group, items }) => (
        <div key={group ?? ''} className="flex flex-col gap-2">
          {group && <h3 className="text-sm font-semibold text-text-muted">{group}</h3>}
          <ul className="flex flex-col gap-3">
            {items.map((i) => (
              <Row key={i.id} inst={i} />
            ))}
          </ul>
        </div>
      ))}
    </section>
  );
}
