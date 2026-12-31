// Treffer von Modrinth, seitenweise. Einmal schmal neben der Liste eines Profils, einmal groß auf der
// Seite „Mods“.
import { useInfiniteQuery } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { MESSAGES, useT, type MessageKey } from '../../i18n';
import { openProjectPage, searchProjects, type SearchHit, type SearchQuery } from '../../lib/content';
import { useSettings } from '../../stores/settings';
import { useGameErrorText } from '../gameText';
import { Icon } from '../Icon';
import { useProfileActions } from '../profiles/useProfiles';
import { Alert, Waiting } from '../ui';
import { ContentPicture } from './ContentPicture';

/** Erst fragen, wenn kurz nichts mehr getippt wurde. */
export function useSettled<T>(value: T, ms = 350): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), ms);
    return () => clearTimeout(timer);
  }, [value, ms]);
  return settled;
}

export function useSearch(query: Omit<SearchQuery, 'offset' | 'limit'>, limit: number, enabled = true) {
  const text = useSettled(query.text);
  const asked = { ...query, text };
  return useInfiniteQuery({
    queryKey: ['mods-search', asked, limit],
    queryFn: ({ pageParam }) => searchProjects({ ...asked, offset: pageParam, limit }),
    initialPageParam: 0,
    getNextPageParam: (last, pages) => {
      const seen = pages.reduce((n, p) => n + p.hits.length, 0);
      return last.hits.length > 0 && seen < last.total ? seen : undefined;
    },
    // Beim Tippen bleibt die alte Liste stehen, bis die neue da ist.
    placeholderData: (old) => old,
    staleTime: 5 * 60 * 1000,
    enabled,
  });
}

export function useCompact() {
  const language = useSettings((s) => s.language);
  return (n: number) => n.toLocaleString(language, { notation: 'compact', maximumFractionDigits: 1 });
}

/** Öffnet die Seite bei Modrinth im Browser. */
export function useOpenPage() {
  const { run } = useProfileActions();
  return (slug: string) => void run(() => openProjectPage(slug));
}

/** So heißen die Mod-Loader bei Modrinth. */
const LOADER_TAGS: Record<string, string> = { fabric: 'Fabric', quilt: 'Quilt', forge: 'Forge', neoforge: 'NeoForge', iris: 'Iris', optifine: 'OptiFine' };

/** Namen von Modrinth-Kategorien. Auflösungen („32x“) stehen so da; was wir sonst nicht kennen
 * (Loader, die der Launcher nicht hat), bleibt leer. */
export function useCategoryName() {
  const t = useT();
  return (id: string): string => {
    const key = `category.${id}`;
    return key in MESSAGES.de ? t(key as MessageKey) : (LOADER_TAGS[id] ?? (/^\d/.test(id) ? id : ''));
  };
}

interface ListProps {
  search: ReturnType<typeof useSearch>;
  children: (hit: SearchHit) => React.ReactNode;
  className?: string;
}

export function SearchResults({ search, children, className = 'grid grid-cols-1 gap-2' }: ListProps) {
  const t = useT();
  const errText = useGameErrorText();
  const hits = search.data?.pages.flatMap((p) => p.hits) ?? [];
  // Zwischen zwei Seiten kann sich bei Modrinth etwas verschieben: Nichts steht doppelt da.
  const once = hits.filter((h, n) => hits.findIndex((o) => o.projectId === h.projectId) === n);
  if (search.isPending) return <Waiting />;
  return (
    <>
      {search.error != null && (
        <Alert>
          {errText(search.error)}{' '}
          <button type="button" onClick={() => void search.refetch()} className="underline">
            {t('login.retry')}
          </button>
        </Alert>
      )}
      {search.data && once.length === 0 && <p className="py-4 text-sm text-text-muted">{t('content.nothingFound')}</p>}
      <ul className={`${className} ${search.isPlaceholderData ? 'opacity-60' : ''}`}>
        {once.map((hit) => (
          <li key={hit.projectId}>{children(hit)}</li>
        ))}
      </ul>
      {search.hasNextPage && (
        <div className="mt-3 text-center">
          <button type="button" disabled={search.isFetchingNextPage} onClick={() => void search.fetchNextPage()} className="dbl-btn dbl-btn--second">
            {t(search.isFetchingNextPage ? 'ui.loading' : 'content.more')}
          </button>
        </div>
      )}
    </>
  );
}

/** Schmale Karte: Bild, Name, Downloads, ein Knopf. */
export function HitCard({ hit, there, disabled, onAdd }: { hit: SearchHit; there: boolean; disabled: boolean; onAdd: () => void }) {
  const t = useT();
  const compact = useCompact();
  const openPage = useOpenPage();
  return (
    <div className="dbl-row flex min-h-[calc(58*var(--u))] items-center gap-3 px-2.5 py-2">
      <ContentPicture sources={[hit.iconUrl]} name={hit.title} />
      <div className="min-w-0 flex-1">
        <button type="button" title={t('content.openPage')} onClick={() => openPage(hit.slug)} className="block max-w-full cursor-pointer truncate text-left font-semibold hover:underline">
          {hit.title}
        </button>
        <p title={hit.description} className="truncate text-xs text-text-muted">
          {t('content.downloads', { n: compact(hit.downloads) })} · {hit.description}
        </p>
      </div>
      {there ? (
        <span title={t('content.there')} className="grid size-8 place-items-center text-success">
          <Icon name="check" size={14} />
          <span className="sr-only">{t('content.there')}</span>
        </span>
      ) : (
        <button type="button" disabled={disabled} aria-label={t('content.addNamed', { name: hit.title })} title={t('content.add')} onClick={onAdd} className="dbl-btn dbl-btn--small dbl-btn--icon">
          <Icon name="plus" size={12} />
        </button>
      )}
    </div>
  );
}
