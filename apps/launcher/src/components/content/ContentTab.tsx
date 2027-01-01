// Reiter „Mods“, „Ressourcenpakete“, „Shader“ und „Datenpakete“ eines Profils: links, was drin ist,
// rechts, was dazu passt. Auf schmalen Fenstern steht nur eines von beiden da.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { open } from '@tauri-apps/plugin-dialog';
import { useState } from 'react';
import { useT } from '../../i18n';
import {
  addContentFiles,
  contentKey,
  contentUpdates,
  findProjects,
  identifyContent,
  listContent,
  openFolder,
  PROJECT_OF,
  RECOMMENDED,
  removeContent,
  restoreContent,
  searchLoaders,
  setContentEnabled,
  SHADER_MOD,
  type ContentItem,
  type ContentKind,
  type ContentUpdate,
  type ContentView,
  type Place,
} from '../../lib/content';
import type { InstanceView } from '../../lib/game';
import { modPicture, packPicture } from '../../lib/pictures';
import { useDownloads } from '../../stores/downloads';
import { useGame } from '../../stores/game';
import { useModsPage } from '../../stores/modsPage';
import { useNav } from '../../stores/navigation';
import { notify } from '../../stores/notices';
import { DownloadStatus } from '../DownloadStatus';
import { useGameErrorText } from '../gameText';
import { Icon } from '../Icon';
import { UpdateLoader } from '../profiles/UpdateLoader';
import { useProfileActions } from '../profiles/useProfiles';
import { Alert, Menu, Pick, SearchField, Switch, Waiting, type MenuItem } from '../ui';
import { useFileDrop } from '../useFileDrop';
import { ContentPicture } from './ContentPicture';
import { HitCard, SearchResults, useOpenPage, useSearch } from './ProjectSearch';
import { TakeDialog } from './TakeDialog';
import { useInstall } from './useInstall';
import { VersionDialog } from './VersionDialog';

const FOLDER: Record<ContentKind, string> = { mod: 'mods', 'resource-pack': 'resourcepacks', shader: 'shaderpacks', 'data-pack': 'datapacks' };
const FILES: Record<ContentKind, string[]> = { mod: ['jar'], 'resource-pack': ['zip'], shader: ['zip'], 'data-pack': ['zip'] };
const NO_ITEMS: ContentView = { items: [], missing: [], unknown: 0, shaderModMissing: false };

export const itemName = (i: ContentItem) => i.origin?.title ?? i.name ?? i.file.replace(/\.disabled$/, '').replace(/\.(jar|zip)$/i, '');
export const itemVersion = (i: ContentItem) => i.origin?.number ?? i.version;

type Show = 'all' | 'on' | 'off' | 'updates' | 'problems';
type Order = 'name' | 'new' | 'size';

/** Was in einem Profil steckt. Unbekannte Dateien werden einmal bei Modrinth nachgefragt, auch wenn
 * mehrere Stellen der Seite die Liste brauchen. Ohne Internet bleibt sie, wie sie ist. */
export function useContent(place: Place, enabled = true) {
  const qc = useQueryClient();
  const key = contentKey(place);
  const list = useQuery({ queryKey: key, queryFn: () => listContent(place), enabled });
  const unknown = list.data?.unknown ?? 0;
  useQuery({
    queryKey: ['content-identify', ...key, unknown],
    queryFn: async () => {
      qc.setQueryData(key, await identifyContent(place));
      return true;
    },
    enabled: enabled && unknown > 0,
    staleTime: Infinity,
    retry: false,
  });
  return list;
}

export function ContentTab({ profile, kind, world = null }: { profile: InstanceView; kind: ContentKind; world?: string | null }) {
  const t = useT();
  const place: Place = { id: profile.id, kind, world };
  const errText = useGameErrorText();
  const { run } = useProfileActions();
  const { install, addMissing, refresh } = useInstall();
  const list = useContent(place);
  const view = list.data ?? NO_ITEMS;
  const downloading = useDownloads((s) => s.running);
  const here = useDownloads((s) => s.instance === profile.id && (s.running || s.error != null || s.cancelled));
  const running = useGame((s) => s.slots[profile.id]?.status === 'running') || profile.running;
  // Mods tauscht man nicht unter einem laufenden Spiel aus, Pakete schon.
  const locked = kind === 'mod' && running;
  const [query, setQuery] = useState('');
  const [show, setShow] = useState<Show>('all');
  const [order, setOrder] = useState<Order>('name');
  const [searching, setSearching] = useState(false);
  const [versionsOf, setVersionsOf] = useState<ContentItem | null>(null);
  const [taking, setTaking] = useState(false);

  const known = view.items.some((i) => i.origin);
  const updates = useQuery({
    queryKey: ['content-updates', profile.id, kind, world, view.items.map((i) => i.origin?.versionId ?? '').join()],
    queryFn: () => contentUpdates(place),
    enabled: known,
    staleTime: 10 * 60 * 1000,
    retry: false,
  });
  const newer = new Map((updates.data ?? []).map((u) => [u.file, u]));
  const lacking = view.missing.filter((m) => m.disabled === null);
  const switchedOff = view.missing.filter((m) => m.disabled !== null);

  const change = async (work: () => Promise<unknown>) => {
    await run(work);
    await refresh(profile.id);
  };
  const toggle = useMutation({ mutationFn: ({ file, on }: { file: string; on: boolean }) => change(() => setContentEnabled(place, file, on)) });
  const remove = (item: ContentItem) =>
    change(async () => {
      const key = await removeContent(place, item.file);
      notify(t('content.removed', { name: itemName(item) }), {
        undo: async () => {
          await restoreContent(place, key);
          await refresh(profile.id);
        },
      });
    });
  const addFiles = (paths: string[]) =>
    change(async () => {
      const { files, failed } = await addContentFiles(place, paths);
      if (files.length > 0) notify(t('content.added', { names: files.join(', ') }));
      for (const f of failed) notify(`${f.file}: ${errText(f.error)}`, { bad: true });
    });
  const pick = async () => {
    const paths = await open({ multiple: true, directory: false, filters: [{ name: FILES[kind].map((e) => `.${e}`).join(', '), extensions: FILES[kind] }] });
    if (paths) await addFiles(Array.isArray(paths) ? paths : [paths]);
  };
  const over = useFileDrop((paths) => void addFiles(paths), !locked && !versionsOf && !taking);
  const update = (list: ContentUpdate[], label: string) => install(place, label, list.map((u) => ({ project: u.projectId, version: u.versionId })));

  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const problem = (i: ContentItem) => i.wrongLoader || i.wrongVersion || view.missing.some((m) => m.neededBy.includes(i.id ?? ''));
  const shown = view.items
    .filter((i) => words.every((w) => [itemName(i), i.file, i.id, ...i.authors].join(' ').toLowerCase().includes(w)))
    .filter((i) => ({ all: true, on: i.enabled, off: !i.enabled, updates: newer.has(i.file), problems: problem(i) })[show])
    .sort((a, b) => (order === 'new' ? b.changed - a.changed : order === 'size' ? b.bytes - a.bytes : 0) || itemName(a).localeCompare(itemName(b), undefined, { sensitivity: 'base' }));

  const vanilla = kind === 'mod' && profile.loader === 'vanilla';
  if (vanilla && view.items.length === 0) return <NoLoader profile={profile} />;

  return (
    <div className={`grid min-h-0 flex-1 grid-cols-1 gap-4 pt-4 @[60rem]/main:grid-cols-[minmax(0,1fr)_calc(330*var(--u))] @[60rem]/main:grid-rows-[minmax(0,1fr)] ${over ? 'dbl-drop--over' : ''}`}>
      <section aria-label={t(`content.title.${kind}`)} className={`dbl-scroll relative min-w-0 flex-col @[60rem]/main:overflow-y-auto ${searching ? 'hidden @[60rem]/main:flex' : 'flex'}`}>
        <div className="flex flex-wrap items-center gap-2">
          <SearchField label={t('content.searchHere')} value={query} onChange={setQuery} className="dbl-field--small min-w-40 flex-1" />
          <Pick label={t('content.show')} value={show} onChange={(e) => setShow(e.target.value as Show)}>
            {(['all', 'on', 'off', 'updates', 'problems'] as const).map((s) => (
              <option key={s} value={s}>
                {t(`content.show.${s}`)}
              </option>
            ))}
          </Pick>
          <Pick label={t('profiles.sort')} value={order} onChange={(e) => setOrder(e.target.value as Order)}>
            {(['name', 'new', 'size'] as const).map((s) => (
              <option key={s} value={s}>
                {t(`content.sort.${s}`)}
              </option>
            ))}
          </Pick>
          {newer.size > 0 && (
            <button type="button" disabled={locked || downloading} onClick={() => void update([...newer.values()], t('content.updating'))} className="dbl-btn dbl-btn--second dbl-btn--small">
              <Icon name="refresh" size={11} />
              {t('content.updateAll', { n: newer.size })}
            </button>
          )}
          <button type="button" onClick={() => setSearching(true)} className="dbl-btn dbl-btn--small @[60rem]/main:hidden">
            <Icon name="plus" size={11} />
            {t('content.find')}
          </button>
          <Menu
            small
            label={t('content.more.menu')}
            items={[
              { icon: 'plus', label: t('content.addFiles'), run: () => void pick(), disabled: locked },
              { icon: 'folder', label: t('instanceSettings.openFolder'), run: () => void run(() => openFolder(profile.id, world ? `saves/${world}/datapacks` : FOLDER[kind])) },
              ...(kind === 'data-pack' ? [] : ([{ icon: 'copy', label: t('take.open'), run: () => setTaking(true), disabled: running }] satisfies MenuItem[])),
              { icon: 'refresh', label: t('content.checkUpdates'), run: () => void (list.refetch(), updates.refetch()), disabled: updates.isFetching },
            ]}
          />
        </div>

        <div className="mt-3 grid grid-cols-1 gap-2 empty:hidden">
          {locked && <p className="text-sm text-text-muted">{t('content.locked')}</p>}
          {here && (
            <div className="dbl-row px-4 py-3">
              <DownloadStatus named />
            </div>
          )}
          {vanilla && <NoLoader profile={profile} short />}
          {view.loaderTooOld && (
            <Note>
              {t('content.loaderTooOld', { by: view.loaderTooOld.neededBy.join(', '), needs: view.loaderTooOld.needs, has: view.loaderTooOld.has })}
              <UpdateLoader id={profile.id} needs={view.loaderTooOld.needs} />
            </Note>
          )}
          {lacking.length > 0 && (
            <Note>
              {t('content.missing', { names: lacking.map((m) => m.id).join(', ') })}
              <button type="button" disabled={locked || downloading} onClick={() => void addMissing(place)} className="dbl-link">
                {t('content.addMissing')}
              </button>
            </Note>
          )}
          {switchedOff.map((m) => (
            <Note key={m.id}>
              {t('content.neededOff', { name: m.id, by: m.neededBy.join(', ') })}
              <button type="button" disabled={locked} onClick={() => toggle.mutate({ file: m.disabled ?? '', on: true })} className="dbl-link">
                {t('content.turnOn')}
              </button>
            </Note>
          ))}
          {view.shaderModMissing && SHADER_MOD[profile.loader] && (
            <Note>
              {t('content.shaderMod')}
              <button
                type="button"
                disabled={running || downloading}
                onClick={() => void install({ id: profile.id, kind: 'mod', world: null }, 'Iris', [{ project: SHADER_MOD[profile.loader] ?? '' }])}
                className="dbl-link"
              >
                {t('content.addMissing')}
              </button>
            </Note>
          )}
        </div>

        <div className="mt-2">
          {list.isPending ? (
            <Waiting />
          ) : list.error ? (
            <Alert>{errText(list.error)}</Alert>
          ) : view.items.length === 0 ? (
            <p className="py-4 text-sm text-text-muted">{t(`content.empty.${kind}`)}</p>
          ) : shown.length === 0 ? (
            <p className="py-4 text-sm text-text-muted">{t('content.nothingHere')}</p>
          ) : (
            <ul className="grid grid-cols-1 gap-2">
              {shown.map((item) => (
                <Row
                  key={item.file}
                  item={item}
                  profile={profile}
                  kind={kind}
                  update={newer.get(item.file)}
                  locked={locked}
                  downloading={downloading}
                  onToggle={(on) => toggle.mutate({ file: item.file, on })}
                  onUpdate={(u) => void update([u], itemName(item))}
                  onVersions={() => setVersionsOf(item)}
                  onRemove={() => void remove(item)}
                />
              ))}
            </ul>
          )}
        </div>
        {kind === 'mod' && !vanilla && <Recommended profile={profile} items={view.items} disabled={locked || downloading} />}
      </section>

      <section aria-label={t('content.find')} className={`dbl-scroll relative min-w-0 border-border @[60rem]/main:-mr-6 @[60rem]/main:block @[60rem]/main:overflow-y-auto @[60rem]/main:border-l @[60rem]/main:pr-6 @[60rem]/main:pl-4 ${searching ? '' : 'hidden'}`}>
        <Finder profile={profile} place={place} items={view.items} disabled={locked || downloading} onBack={() => setSearching(false)} />
      </section>

      {versionsOf?.origin && (
        <VersionDialog
          project={versionsOf.origin.projectId}
          title={itemName(versionsOf)}
          kind={PROJECT_OF[kind]}
          profile={profile}
          current={versionsOf.origin.versionId}
          onClose={() => setVersionsOf(null)}
          onPick={(version) => {
            setVersionsOf(null);
            void install(place, itemName(versionsOf), [{ project: versionsOf.origin?.projectId ?? '', version }]);
          }}
        />
      )}
      {taking && <TakeDialog profile={profile} onClose={() => setTaking(false)} />}
    </div>
  );
}

function Note({ children }: { children: React.ReactNode }) {
  return (
    <div role="alert" className="flex flex-wrap items-center gap-x-3 gap-y-1 border border-border bg-surface px-3 py-2 text-sm text-warning">
      <Icon name="warn" size={13} />
      {children}
    </div>
  );
}

interface RowProps {
  item: ContentItem;
  profile: InstanceView;
  kind: ContentKind;
  update: ContentUpdate | undefined;
  locked: boolean;
  downloading: boolean;
  onToggle: (on: boolean) => void;
  onUpdate: (u: ContentUpdate) => void;
  onVersions: () => void;
  onRemove: () => void;
}

function Row({ item, profile, kind, update, locked, downloading, onToggle, onUpdate, onVersions, onRemove }: RowProps) {
  const t = useT();
  const name = itemName(item);
  const version = itemVersion(item);
  const own = kind === 'mod' ? item.icon && modPicture(profile.id, item.icon) : kind === 'resource-pack' && item.icon ? packPicture(profile.id, item.file) : null;
  const { origin } = item;
  const openPage = useOpenPage();
  return (
    <li className="dbl-row flex min-h-[calc(62*var(--u))] items-center gap-3 px-3 py-2">
      <span className={item.enabled ? '' : 'opacity-50'}>
        <ContentPicture sources={[origin?.iconUrl, own]} name={name} />
      </span>
      <div className="min-w-0 flex-1">
        <p title={item.file} className={`truncate font-semibold ${item.enabled ? '' : 'text-text-muted'}`}>
          {name}
        </p>
        <p className="truncate text-xs text-text-muted">
          {version ?? item.file}
          {update && <span className="text-success"> → {update.number}</span>}
          {!item.enabled && ` · ${t('content.off')}`}
          {item.authors.length > 0 && ` · ${item.authors.slice(0, 2).join(', ')}`}
        </p>
        {(item.wrongLoader || item.wrongVersion) && (
          <p className="flex items-center gap-1.5 text-xs text-warning">
            <Icon name="warn" size={11} />
            {t(item.wrongLoader ? 'content.wrongLoader' : 'content.wrongVersion')}
          </p>
        )}
      </div>
      {update && (
        <button type="button" disabled={locked || downloading} aria-label={t('content.updateNamed', { name })} onClick={() => onUpdate(update)} className="dbl-btn dbl-btn--second dbl-btn--small">
          <Icon name="refresh" size={11} />
          <span className="hidden @[72rem]/main:inline">{t('content.update')}</span>
        </button>
      )}
      <Switch label={t('content.enabled', { name })} checked={item.enabled} disabled={locked} onChange={onToggle} />
      <Menu
        small
        label={t('content.menuOf', { name })}
        items={[
          ...(origin
            ? ([
                { icon: 'layers', label: t('content.otherVersion'), run: onVersions, disabled: locked || downloading },
                { icon: 'globe', label: t('content.openPage'), run: () => openPage(origin.slug) },
              ] satisfies MenuItem[])
            : []),
          { icon: 'trash', label: t('content.remove'), run: onRemove, disabled: locked, bad: true },
        ]}
      />
    </li>
  );
}

/** Mods brauchen einen Loader. Der lässt sich in den Einstellungen nachträglich wählen. */
function NoLoader({ short = false }: { profile: InstanceView; short?: boolean }) {
  const t = useT();
  if (short) return <Note>{t('content.noLoader')}</Note>;
  return (
    <div className="grid justify-items-center gap-3 py-12 text-center">
      <Icon name="mods" size={36} className="text-accent" />
      <p className="dbl-px">{t('content.noLoaderTitle')}</p>
      <p className="max-w-md text-sm text-text-muted">{t('content.noLoader')}</p>
    </div>
  );
}

/** Eine Handvoll Mods, die fast immer gut tun. Verschwindet, wenn alle da sind. */
function Recommended({ profile, items, disabled }: { profile: InstanceView; items: ContentItem[]; disabled: boolean }) {
  const t = useT();
  const { install } = useInstall();
  const slugs = RECOMMENDED[profile.loader] ?? [];
  const title = t(profile.loader === 'fabric' ? 'pack.title' : 'content.recommended');
  const there = new Set(items.map((i) => i.origin?.slug));
  const open = slugs.filter((s) => !there.has(s));
  const projects = useQuery({ queryKey: ['mods-projects', slugs], queryFn: () => findProjects([...slugs]), enabled: open.length > 0, staleTime: 60 * 60 * 1000, retry: false });
  const lacking = (projects.data ?? []).filter((p) => open.includes(p.slug));
  if (lacking.length === 0) return null;
  return (
    <section aria-label={title} className="dbl-row mt-4 flex flex-wrap items-center gap-3 px-4 py-3">
      <div className="min-w-56 flex-1">
        <h3 className="dbl-px">{title}</h3>
        <p className="text-xs text-text-muted">{t(profile.loader === 'fabric' ? 'pack.text' : 'content.recommendedText')}</p>
        <p className="mt-1 text-sm">{lacking.map((p) => p.title).join(', ')}</p>
      </div>
      <button
        type="button"
        disabled={disabled}
        onClick={() =>
          void install(
            { id: profile.id, kind: 'mod', world: null },
            title,
            lacking.map((p) => ({ project: p.projectId })),
            true,
          )
        }
        className="dbl-btn"
      >
        <Icon name="plus" size={12} />
        {t('content.addAll', { n: lacking.length })}
      </button>
    </section>
  );
}

function Finder({ profile, place, items, disabled, onBack }: { profile: InstanceView; place: Place; items: ContentItem[]; disabled: boolean; onBack: () => void }) {
  const t = useT();
  const go = useNav((s) => s.go);
  const { install } = useInstall();
  const [text, setText] = useState('');
  const kind = PROJECT_OF[place.kind];
  const loaders = searchLoaders(kind, profile.loader);
  const possible = kind !== 'mod' || loaders.length > 0;
  const search = useSearch({ kind, text, loaders, versions: [profile.minecraft], categories: [], side: null, sort: text.trim() ? 'relevance' : 'downloads' }, 12, possible);
  const there = new Set(items.map((i) => i.origin?.projectId));
  return (
    <div className="grid grid-cols-1 gap-3">
      <div className="flex items-center gap-2">
        <button type="button" aria-label={t('nav.back')} onClick={onBack} className="dbl-btn dbl-btn--second dbl-btn--small dbl-btn--icon @[60rem]/main:hidden">
          <Icon name="back" size={12} />
        </button>
        <SearchField label={t(`content.search.${place.kind}`)} value={text} onChange={setText} className="flex-1" />
      </div>
      {possible && (
        <SearchResults search={search}>
          {(hit) => <HitCard hit={hit} there={there.has(hit.projectId)} disabled={disabled} onAdd={() => void install(place, hit.title, [{ project: hit.projectId }])} />}
        </SearchResults>
      )}
      <p className="flex gap-2 text-xs text-text-muted">
        <Icon name="check" size={12} className="mt-0.5 text-success" />
        <span>{t(kind === 'mod' ? 'content.fitsLoader' : 'content.fits', { version: profile.minecraft, loader: LOADER[profile.loader] ?? profile.loader })}</span>
      </p>
      <p className="flex gap-2 text-xs text-text-muted">
        <Icon name="import" size={12} className="mt-0.5" />
        <span>{t('content.dropHint')}</span>
      </p>
      {kind !== 'datapack' && (
        <button type="button" onClick={() => {
            useModsPage.getState().set({ kind, text, categories: [], side: null, fitting: true });
            go('mods', { profile: profile.id });
          }} className="dbl-link justify-self-start text-sm text-text-muted">
          {t('content.moreFilters')}
        </button>
      )}
    </div>
  );
}
const LOADER: Record<string, string> = { fabric: 'Fabric', quilt: 'Quilt', forge: 'Forge', 'neo-forge': 'NeoForge' };
