import { useT, type MessageKey } from '../i18n';
import type { PageId } from '../stores/navigation';

/** In welcher Roadmap-Phase kommt welche Seite? */
const PHASE: Record<PageId, number> = {
  home: 1,
  instances: 1,
  settings: 1,
  darkbot: 1,
  mods: 2,
  worlds: 2,
  cosmetics: 3,
  owner: 3,
  friends: 4,
  servers: 4,
};

export function Placeholder({ page }: { page: PageId }) {
  const t = useT();
  return (
    <section className="flex h-full flex-col items-start gap-2 p-10">
      <h1 className="font-pixel text-3xl text-text">{t(`nav.${page}` as MessageKey)}</h1>
      <p className="text-text-muted">
        {t('placeholder.title')} · {t('placeholder.phase', { phase: PHASE[page] })}
      </p>
    </section>
  );
}
