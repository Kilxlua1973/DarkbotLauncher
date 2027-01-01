// Alles von Modrinth: Modpacks (werden ein eigenes Profil), Mods, Ressourcenpakete, Shader und
// Datenpakete, mit Filtern. Das oben gewählte Profil bestimmt, was passt; beim Installieren fragt ein
// Fenster, in welches es soll.
import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { ContentPicture } from '../components/content/ContentPicture';
import { useContent } from '../components/content/ContentTab';
import { InstallDialog } from '../components/content/InstallDialog';
import { SearchResults, useCategoryName, useCompact, useOpenPage, useSearch } from '../components/content/ProjectSearch';
import { useInstall } from '../components/content/useInstall';
import { VersionDialog } from '../components/content/VersionDialog';
import { DownloadStatus } from '../components/DownloadStatus';
import { Header } from '../components/Header';
import { Icon, type IconName } from '../components/Icon';
import { loaderText } from '../components/profiles/ProfileRow';
import { useProfileActions, useProfiles } from '../components/profiles/useProfiles';
import { Pick, SearchField } from '../components/ui';
import { useT } from '../i18n';
import { CATEGORIES, CONTENT_OF, listWorlds, searchLoaders, worldsKey, type Place, type ProjectKind, type SearchHit, type SearchSort } from '../lib/content';
import { LOADER_KINDS, LOADER_NAMES, type InstanceView } from '../lib/game';
import { timeAgo } from '../lib/profiles';
import { isTauri } from '../lib/tauri';
import { listVersions } from '../lib/versions';
import { useDownloads } from '../stores/downloads';
import { useGame } from '../stores/game';
import { useModsPage } from '../stores/modsPage';
import { useNav } from '../stores/navigation';
import { useSettings } from '../stores/settings';

const KINDS: { id: ProjectKind; icon: IconName }[] = [
  { id: 'mod', icon: 'mods' },
  { id: 'modpack', icon: 'package' },
  { id: 'resourcepack', icon: 'picture' },
  { id: 'shader', icon: 'sun' },
  { id: 'datapack', icon: 'database' },
];
const NOWHERE: Place = { id: '', kind: 'mod', world: null };
const SORTS: SearchSort[] = ['relevance', 'downloads', 'follows', 'updated', 'newest'];

export function Mods() {
  const t = useT();
  if (!isTauri()) {
    return (
      <>
        <Header title={t('nav.mods')} />
        <p className="p-6 text-text-muted">{t('settings.desktopOnly')}</p>
      </>
    );
  }
  return <Browser />;
}

/** Ohne Wahl: das zuletzt gespielte Profil, bei Mods eines mit Loader. */
export function targetOf(profiles: InstanceView[], chosen: string | null, kind: ProjectKind): InstanceView | null {
  if (kind === 'modpack') return null;
  const picked = profiles.find((p) => p.id === chosen);
  if (picked) return picked;
  const fits = (p: InstanceView) => kind !== 'mod' || searchLoaders('mod', p.loader).length > 0;
  return profiles.filter(fits).reduce<InstanceView | null>((a, b) => (a && (a.lastPlayedAt ?? 0) >= (b.lastPlayedAt ?? 0) ? a : b), null);
}

function Browser() {
  const t = useT();
  const nav = useNav();
  const filter = useModsPage();
  const category = useCategoryName();
  const language = useSettings((s) => s.language);
  const list = useProfiles();
  const profiles = list.data?.instances ?? [];
  const { kind } = filter;
  const target = targetOf(profiles, nav.profile, kind);
  const [world, setWorld] = useState('');
  const [installing, setInstalling] = useState<SearchHit | null>(null);
  const worlds = useQuery({ queryKey: worldsKey(target?.id ?? ''), queryFn: () => listWorlds(target?.id ?? ''), enabled: kind === 'datapack' && target !== null });
  const intoWorld = worlds.data?.find((w) => w.folder === world) ?? worlds.data?.[0];
  const place: Place | null = kind !== 'modpack' && target && (kind !== 'datapack' || intoWorld) ? { id: target.id, kind: CONTENT_OF[kind], world: kind === 'datapack' ? (intoWorld?.folder ?? null) : null } : null;

  const versions = useQuery({ queryKey: ['versions', false, false], queryFn: () => listVersions(false, false), staleTime: 10 * 60 * 1000 });
  const fitted = target !== null && filter.fitting;
  const withLoader = kind === 'mod' || kind === 'modpack';
  const search = useSearch(
    {
      kind,
      text: filter.text,
      loaders: fitted ? searchLoaders(kind, target.loader) : withLoader && filter.loader ? [filter.loader === 'neo-forge' ? 'neoforge' : filter.loader] : [],
      versions: fitted ? [target.minecraft] : filter.version ? [filter.version] : [],
      categories: filter.categories,
      side: filter.side,
      sort: filter.sort,
    },
    20,
    // Erst mit den Profilen steht fest, was passt.
    !list.isPending,
  );
  const content = useContent(place ?? NOWHERE, place !== null);
  const there = new Set(place ? content.data?.items.map((i) => i.origin?.projectId) : []);
  const total = search.data?.pages[0]?.total;
  const loads = useDownloads((s) => (s.instance === null || s.instance === target?.id) && (s.running || s.error != null || s.cancelled));
  const vanilla = kind === 'mod' && target !== null && searchLoaders('mod', target.loader).length === 0;

  return (
    <>
      <Header title={t('nav.mods')} />
      <section aria-label={t('nav.mods')} className="dbl-scroll relative min-h-0 flex-1 overflow-y-auto px-6 pt-3 pb-5">
        <div role="tablist" aria-label={t('mods.kinds')} className="dbl-tabs">
          {KINDS.map((k) => (
            <button key={k.id} type="button" role="tab" aria-selected={k.id === kind} onClick={() => filter.set({ kind: k.id, categories: [], side: null })} className="dbl-px">
              <Icon name={k.icon} size={12} />
              {t(`mods.kind.${k.id}`)}
            </button>
          ))}
        </div>

        <div className="mt-4 flex flex-wrap items-center gap-2">
          <SearchField label={t(`mods.search.${kind}`)} value={filter.text} onChange={(text) => filter.set({ text })} className="min-w-56 flex-1" />
          {kind === 'modpack' ? (
            <p className="text-sm text-text-muted">{t('mods.packHint')}</p>
          ) : (
            <span className="dbl-pick h-[calc(36*var(--u))]!">
              <span>
                <label htmlFor="mods-target">{t('mods.into')}</label>:
              </span>
              <select id="mods-target" value={target?.id ?? ''} disabled={profiles.length === 0} onChange={(e) => nav.go('mods', { profile: e.target.value })}>
                {!target && <option value="">{t('mods.noProfile')}</option>}
                {profiles.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.minecraft}
                    {p.loader === 'vanilla' ? '' : `, ${LOADER_NAMES[p.loader] ?? p.loader}`})
                  </option>
                ))}
              </select>
              <Icon name="down" size={10} />
            </span>
          )}
        </div>
        <div className="mt-3 flex flex-wrap items-center gap-2">
          <Pick label={t('profiles.sort')} value={filter.sort} onChange={(e) => filter.set({ sort: e.target.value as SearchSort })}>
            {SORTS.map((s) => (
              <option key={s} value={s}>
                {t(`mods.sort.${s}`)}
              </option>
            ))}
          </Pick>
          <Pick label={t('mods.category')} value={filter.categories[0] ?? ''} onChange={(e) => filter.set({ categories: e.target.value ? [e.target.value] : [] })}>
            <option value="">{t('group.all')}</option>
            {CATEGORIES[kind].map((c) => (
              <option key={c} value={c}>
                {category(c)}
              </option>
            ))}
          </Pick>
          {withLoader && (
            <Pick label={t('mods.side')} value={filter.side ?? ''} onChange={(e) => filter.set({ side: (e.target.value || null) as 'client' | 'server' | null })}>
              <option value="">{t('group.all')}</option>
              <option value="client">{t('mods.side.client')}</option>
              <option value="server">{t('mods.side.server')}</option>
            </Pick>
          )}
          {target && (
            <label className="flex items-center gap-2 text-sm">
              <input type="checkbox" checked={filter.fitting} onChange={(e) => filter.set({ fitting: e.target.checked })} />
              {t('mods.fitting', { fits: kind === 'mod' ? `${target.minecraft}, ${loaderText(target)}` : target.minecraft })}
            </label>
          )}
          {!fitted && (
            <>
              <Pick label={t('instances.version')} value={filter.version} onChange={(e) => filter.set({ version: e.target.value })}>
                <option value="">{t('group.all')}</option>
                {(versions.data?.versions ?? []).map((v) => (
                  <option key={v.id}>{v.id}</option>
                ))}
              </Pick>
              {withLoader && (
                <Pick label={t('profiles.loader')} value={filter.loader} onChange={(e) => filter.set({ loader: e.target.value })}>
                  <option value="">{t('group.all')}</option>
                  {LOADER_KINDS.map((k) => (
                    <option key={k} value={k}>
                      {LOADER_NAMES[k]}
                    </option>
                  ))}
                </Pick>
              )}
            </>
          )}
          {kind === 'datapack' && target && (
            <Pick label={t('instanceSettings.qpWorld')} value={intoWorld?.folder ?? ''} disabled={!intoWorld} onChange={(e) => setWorld(e.target.value)}>
              {!intoWorld && <option value="">–</option>}
              {(worlds.data ?? []).map((w) => (
                <option key={w.folder} value={w.folder}>
                  {w.name}
                </option>
              ))}
            </Pick>
          )}
          <p role="status" className="ml-auto text-sm text-text-muted">
            {total !== undefined && t('mods.total', { n: total.toLocaleString(language) })}
          </p>
        </div>

        <div className="mt-3 grid grid-cols-1 gap-2 empty:hidden">
          {loads && (
            <div className="dbl-row px-4 py-3">
              <DownloadStatus named />
            </div>
          )}
          {kind === 'datapack' && list.data && !target && <p className="text-sm text-warning">{t('mods.needProfile')}</p>}
          {vanilla && <p className="text-sm text-warning">{t('content.noLoader')}</p>}
          {kind === 'datapack' && target && worlds.data && !intoWorld && <p className="text-sm text-warning">{t('content.noWorld')}</p>}
        </div>

        <div className="mt-3">
          <SearchResults search={search}>{(hit) => <Card hit={hit} kind={kind} place={place} target={target} there={there.has(hit.projectId)} blocked={vanilla} onInstall={() => setInstalling(hit)} />}</SearchResults>
        </div>
        <p className="mt-4 text-xs text-text-muted">{t('mods.source')}</p>
      </section>
      {installing && kind !== 'modpack' && kind !== 'datapack' && (
        <InstallDialog project={installing.projectId} title={installing.title} kind={kind} first={target?.id ?? null} onClose={() => setInstalling(null)} />
      )}
    </>
  );
}

interface CardProps {
  hit: SearchHit;
  kind: ProjectKind;
  place: Place | null;
  target: InstanceView | null;
  /** Im gewählten Profil ist es schon. */
  there: boolean;
  blocked: boolean;
  /** Fragt, in welches Profil. */
  onInstall: () => void;
}

function Card({ hit, kind, place, target, there, blocked, onInstall }: CardProps) {
  const t = useT();
  const compact = useCompact();
  const category = useCategoryName();
  const language = useSettings((s) => s.language);
  const openPage = useOpenPage();
  const { install } = useInstall();
  const { installPack } = useProfileActions();
  const downloading = useDownloads((s) => s.running);
  const running = useGame((s) => kind === 'mod' && target !== null && (s.slots[target.id]?.status === 'running' || target.running));
  const [choosing, setChoosing] = useState(false);
  const pack = kind === 'modpack';
  const asks = !pack && kind !== 'datapack';
  const off = downloading || running || blocked || (!pack && !place);
  const add = (version: string | null) => {
    if (pack) void installPack(hit.title, hit.projectId, version);
    else if (place) void install(place, hit.title, [{ project: hit.projectId, ...(version ? { version } : {}) }]);
  };
  const updated = timeAgo(Math.floor(Date.parse(hit.updated) / 1000), Math.floor(Date.now() / 1000), language);
  return (
    <article aria-label={hit.title} className="dbl-row flex items-center gap-4 px-4 py-3">
      <ContentPicture sources={[hit.iconUrl]} name={hit.title} size={56} />
      <div className="min-w-0 flex-1">
        <h2 className="truncate">
          <button type="button" title={t('content.openPage')} onClick={() => openPage(hit.slug)} className="cursor-pointer font-semibold hover:underline">
            {hit.title}
          </button>
          <span className="ml-2 text-sm font-normal text-text-muted">{t('mods.by', { author: hit.author })}</span>
        </h2>
        <p className="line-clamp-2 text-sm">{hit.description}</p>
        <p className="dbl-info mt-1">
          <span title={t('mods.downloads')}>
            <Icon name="download" size={11} />
            {compact(hit.downloads)}
          </span>
          <span title={t('mods.follows')}>
            <Icon name="star" size={11} />
            {compact(hit.follows)}
          </span>
          {updated && (
            <span title={t('mods.updated')}>
              <Icon name="refresh" size={11} />
              {updated}
            </span>
          )}
          {hit.categories
            .map(category)
            .filter(Boolean)
            .slice(0, 4)
            .map((name) => (
              <span key={name} className="hidden! border border-border px-1.5 @[60rem]/main:inline-flex!">
                {name}
              </span>
            ))}
        </p>
      </div>
      {there && (
        <span className="flex items-center gap-2 text-sm text-success">
          <Icon name="check" size={12} />
          {t('content.there')}
        </span>
      )}
      <button type="button" disabled={off} aria-label={t('mods.chooseNamed', { name: hit.title })} title={t('content.otherVersion')} onClick={() => setChoosing(true)} className="dbl-btn dbl-btn--second dbl-btn--icon">
        <Icon name="layers" size={13} />
      </button>
      {(asks || !there) && (
        <button type="button" disabled={!asks && off} aria-haspopup={asks ? 'dialog' : undefined} aria-label={t('mods.installNamed', { name: hit.title })} onClick={() => (asks ? onInstall() : add(null))} className="dbl-btn">
          <Icon name="download" size={12} />
          {t('mods.install')}
        </button>
      )}
      {choosing && (
        <VersionDialog
          project={hit.projectId}
          title={hit.title}
          kind={kind}
          profile={target}
          onClose={() => setChoosing(false)}
          onPick={(version) => {
            setChoosing(false);
            add(version);
          }}
        />
      )}
    </article>
  );
}
