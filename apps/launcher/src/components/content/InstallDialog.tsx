// „Installieren“: In welches Profil? Ein Fenster mit allen Profilen; was schon drin ist, hat einen Haken.
// Es bleibt offen, damit dasselbe gleich in mehrere kann.
import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useT } from '../../i18n';
import { CONTENT_OF, installTargets, projectVersions, searchLoaders, type ContentKind, type Place, type ProjectKind, type ProjectVersion } from '../../lib/content';
import { LOADER_KINDS, LOADER_NAMES, type InstanceView, type LoaderKind } from '../../lib/game';
import { useDownloads } from '../../stores/downloads';
import { useGame } from '../../stores/game';
import { DownloadStatus } from '../DownloadStatus';
import { useGameErrorText } from '../gameText';
import { Icon } from '../Icon';
import { Picture } from '../Picture';
import { NewProfileDialog, type Wished } from '../profiles/NewProfile';
import { useProfileActions, useProfiles } from '../profiles/useProfiles';
import { Alert, Dialog, SearchField, Waiting } from '../ui';
import { useInstall } from './useInstall';

interface Props {
  project: string;
  title: string;
  kind: Exclude<ProjectKind, 'modpack' | 'datapack'>;
  /** Steht ganz vorn: das Profil, für das gerade gesucht wurde. */
  first: string | null;
  onClose: () => void;
}

const recent = (a: InstanceView, b: InstanceView) => (b.lastPlayedAt ?? 0) - (a.lastPlayedAt ?? 0);

export function InstallDialog({ project, title, kind, first, onClose }: Props) {
  const t = useT();
  const errText = useGameErrorText();
  const content = CONTENT_OF[kind];
  const list = useProfiles();
  const targets = useQuery({ queryKey: ['content-targets', project, content], queryFn: () => installTargets(project, content), gcTime: 0 });
  const { install } = useInstall();
  const { reload } = useProfileActions();
  const busy = useDownloads((s) => s.running);
  const told = useDownloads((s) => s.running || s.error != null || s.cancelled);
  const [query, setQuery] = useState('');
  const [into, setInto] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);

  const all = list.data?.instances ?? [];
  const lastPlayed = all.filter((p) => p.lastPlayedAt).sort(recent)[0]?.id;
  const sorted = [...all].sort((a, b) => Number(b.id === first) - Number(a.id === first) || recent(a, b));
  const found = sorted.filter((p) => p.name.toLowerCase().includes(query.trim().toLowerCase()));

  const put = async (id: string) => {
    setInto(id);
    const place: Place = { id, kind: content, world: null };
    await install(place, title, [{ project }]);
    await targets.refetch();
  };
  const created = async (inst: InstanceView) => {
    await reload();
    setQuery('');
    await put(inst.id);
  };

  return (
    <Dialog
      title={
        <span className="flex items-center gap-3">
          <Icon name="download" size={16} />
          <span className="truncate">{t('install.title', { name: title })}</span>
        </span>
      }
      onClose={onClose}
      width={720}
    >
      <div className="grid grid-cols-1 gap-4">
        <SearchField label={t('install.search')} value={query} onChange={setQuery} />
        {targets.error != null && (
          <div className="flex flex-wrap items-center gap-3">
            <Alert>{errText(targets.error)}</Alert>
            <button type="button" onClick={() => void targets.refetch()} className="dbl-btn dbl-btn--second dbl-btn--small">
              {t('login.retry')}
            </button>
          </div>
        )}
        {list.isPending ? (
          <Waiting />
        ) : found.length === 0 ? (
          <p className="py-4 text-sm text-text-muted">{t(all.length === 0 ? 'install.noProfiles' : 'content.nothingHere')}</p>
        ) : (
          <ul className="dbl-scroll relative grid max-h-[calc(400*var(--u))] grid-cols-2 gap-2 overflow-y-auto pr-1">
            {found.map((p) => {
              const target = targets.data?.find((x) => x.id === p.id);
              return (
                <Target
                  key={p.id}
                  profile={p}
                  kind={content}
                  state={target ? (target.there ? 'there' : target.fits ? 'fits' : 'none') : targets.isPending ? 'asking' : 'unknown'}
                  lastPlayed={p.id === lastPlayed}
                  loading={busy && into === p.id}
                  busy={busy}
                  onPut={() => void put(p.id)}
                />
              );
            })}
          </ul>
        )}
        {told && into && <DownloadStatus named />}
        <div className="dbl-foot border-t border-border pt-4">
          <button type="button" disabled={busy || !list.data} onClick={() => setCreating(true)} className="dbl-btn dbl-btn--second">
            <Icon name="plus" size={12} />
            {t('profiles.new')}
          </button>
        </div>
      </div>
      {creating && <NewProfile project={project} title={title} kind={kind} profiles={all} onClose={() => setCreating(false)} onCreated={(inst) => void created(inst)} />}
    </Dialog>
  );
}

interface TargetProps {
  profile: InstanceView;
  kind: ContentKind;
  state: 'there' | 'fits' | 'none' | 'asking' | 'unknown';
  lastPlayed: boolean;
  /** Gerade kommt es hier hinein. */
  loading: boolean;
  /** Irgendetwas lädt gerade: Es geht nur eines nach dem anderen. */
  busy: boolean;
  onPut: () => void;
}

function Target({ profile: p, kind, state, lastPlayed, loading, busy, onPut }: TargetProps) {
  const t = useT();
  const running = useGame((s) => s.slots[p.id]?.status === 'running') || p.running;
  const loaderless = kind === 'mod' && searchLoaders('mod', p.loader).length === 0;
  // Pakete darf man auch im laufenden Spiel tauschen, Mods nicht.
  const why = state === 'none' ? t(loaderless ? 'install.noLoader' : 'install.noVersion') : state === 'fits' && kind === 'mod' && running ? t('install.running') : null;
  return (
    <li aria-label={p.name} className={`dbl-row flex min-w-0 items-center gap-3 p-2.5 ${state === 'none' ? 'dbl-row--off' : ''}`}>
      <Picture profile={p} size={46} />
      <div className="min-w-0 flex-1">
        <p className="dbl-px truncate" title={p.name}>
          {p.name}
        </p>
        <p className="truncate text-xs text-text-muted">{`Minecraft ${p.minecraft}${p.loader === 'vanilla' ? '' : ` · ${LOADER_NAMES[p.loader] ?? p.loader}`}`}</p>
        {lastPlayed && <span className="dbl-badge">{t('profiles.sort.recent')}</span>}
        {why && <p className="text-xs text-warning">{why}</p>}
      </div>
      {state === 'there' ? (
        <span role="img" aria-label={t('content.there')} title={t('content.there')} className="flex w-9 justify-center text-success">
          <Icon name="check" size={16} />
        </span>
      ) : state === 'asking' || loading ? (
        <span className="flex w-9 justify-center">
          <span className="dbl-spinner inline-block size-2.5 bg-accent" aria-hidden="true" />
        </span>
      ) : (
        state === 'fits' && (
          <button type="button" disabled={busy || why !== null} aria-label={t('install.into', { name: p.name })} title={t('install.into', { name: p.name })} onClick={onPut} className="dbl-btn dbl-btn--good dbl-btn--icon">
            <Icon name="download" size={14} />
          </button>
        )
      )}
    </li>
  );
}

/** Womit ein neues Profil anfangen sollte, damit das hier auch hineinpasst. */
export function wishOf(kind: ProjectKind, versions: ProjectVersion[]): Pick<Wished, 'loader' | 'minecraft'> {
  const runs = (v: ProjectVersion, loader: LoaderKind) => v.loaders.includes(searchLoaders('mod', loader)[0] ?? '');
  const ready = versions.filter((v) => kind !== 'mod' || LOADER_KINDS.some((k) => runs(v, k)));
  const best = ready.find((v) => v.kind === 'release') ?? ready[0];
  // Modrinth nennt die neueste zuletzt; Testversionen von Minecraft heißen anders.
  const minecraft = best?.minecraft.filter((m) => /^\d+(\.\d+)+$/.test(m)).at(-1);
  // Viele Mods haben je Loader eine eigene Fassung: für dieselbe Minecraft-Version den ersten aus unserer Liste.
  const same = ready.filter((v) => v.kind === best?.kind && minecraft && v.minecraft.includes(minecraft));
  // Shader brauchen einen Mod, der sie zeigt, und der braucht einen Loader.
  const loader = kind === 'mod' ? LOADER_KINDS.find((k) => (same.length > 0 ? same : ready).some((v) => runs(v, k))) : kind === 'shader' ? 'fabric' : undefined;
  return { ...(loader ? { loader } : {}), ...(minecraft ? { minecraft } : {}) };
}

type NewProps = Omit<Props, 'first'> & { profiles: InstanceView[]; onCreated: (inst: InstanceView) => void };

function NewProfile({ project, title, kind, profiles, onClose, onCreated }: NewProps) {
  const t = useT();
  const versions = useQuery({ queryKey: ['mods-versions', project, [], []], queryFn: () => projectVersions(project, [], []), staleTime: 5 * 60 * 1000 });
  // Ohne Antwort geht es auch, nur ohne Vorschlag.
  if (versions.isPending) return null;
  return <NewProfileDialog profiles={profiles} wished={{ ...wishOf(kind, versions.data ?? []), hint: t('install.newHint', { name: title }), onCreated }} onClose={onClose} />;
}
