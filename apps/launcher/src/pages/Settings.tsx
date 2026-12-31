// Einstellungen: links Suche und Bereiche, rechts die Abschnitte dazu.
import { useMutation } from '@tanstack/react-query';
import { useLayoutEffect, useRef, useState, type ComponentType } from 'react';
import { useGameErrorText } from '../components/gameText';
import { AboutSection, LicensesSection } from '../components/settings/about';
import { AccentSection, AccessibilitySection, LanguageSection, ThemeSection } from '../components/settings/display';
import { JavaSettings } from '../components/settings/JavaSettings';
import { BehaviorSection, DownloadsSection } from '../components/settings/launcher';
import { CATEGORIES, findSections, sectionElementId, SECTIONS, type CategoryId, type SectionId } from '../components/settings/sections';
import { SettingsIcon } from '../components/settings/SettingsIcon';
import { StorageSettings } from '../components/settings/StorageSettings';
import { useT } from '../i18n';
import { openDataFolder } from '../lib/storage';
import { isTauri } from '../lib/tauri';
import { useNav } from '../stores/navigation';
import { isOwner, useSession } from '../stores/session';

const CONTENT: Record<SectionId, ComponentType> = {
  language: LanguageSection,
  accent: AccentSection,
  behavior: BehaviorSection,
  downloads: DownloadsSection,
  theme: ThemeSection,
  accessibility: AccessibilitySection,
  java: JavaSettings,
  storage: StorageSettings,
  about: AboutSection,
  licenses: LicensesSection,
};

export function Settings() {
  const t = useT();
  const errText = useGameErrorText();
  const { go, previous } = useNav();
  const owner = isOwner(useSession((s) => s.confirmedRole));
  const [category, setCategory] = useState<CategoryId>('general');
  const [query, setQuery] = useState('');
  const [reached, setReached] = useState<SectionId | null>(null);
  const content = useRef<HTMLDivElement>(null);
  const searchField = useRef<HTMLInputElement>(null);
  // Nach einem Klick links bleibt der Abschnitt markiert, auch wenn er nicht ganz nach oben rücken kann.
  const jumped = useRef(false);
  const folder = useMutation({ mutationFn: () => openDataFolder() });

  const searching = query.trim() !== '';
  const found = findSections(query);
  const areas = CATEGORIES.map((area) => {
    const sections: readonly SectionId[] = area.sections;
    return { ...area, sections: searching ? sections.filter((id) => found.includes(id)) : sections, open: searching || area.id === category };
  }).filter((area) => area.sections.length > 0);
  const shown = areas.filter((area) => area.open).flatMap((area) => area.sections);
  const current = reached && shown.includes(reached) ? reached : shown[0];

  useLayoutEffect(() => {
    jumped.current = false;
    setReached(null);
    if (content.current) content.current.scrollTop = 0;
  }, [category, query]);

  const onScroll = () => {
    const box = content.current;
    if (!box || jumped.current) return;
    const line = box.getBoundingClientRect().top + 80;
    const passed = shown.filter((id) => (document.getElementById(sectionElementId(id))?.getBoundingClientRect().top ?? Infinity) < line);
    const atEnd = box.scrollTop > 0 && box.scrollTop + box.clientHeight >= box.scrollHeight - 2;
    setReached((atEnd ? shown.at(-1) : passed.at(-1)) ?? null);
  };
  const byHand = () => {
    jumped.current = false;
  };
  const jump = (id: SectionId) => {
    jumped.current = true;
    setReached(id);
    // Mit dem Fokus auf der Überschrift geht es mit der Tabulatortaste in diesem Abschnitt weiter.
    document.getElementById(`${sectionElementId(id)}-title`)?.focus({ preventScroll: true });
    document.getElementById(sectionElementId(id))?.scrollIntoView({ block: 'start' });
  };

  return (
    <div className="dbl-home-bg @container h-full p-4">
      <section aria-labelledby="settings-title" className="flex h-full flex-col border border-b-2 border-accent bg-panel text-text">
        <header className="flex flex-wrap items-center gap-x-4 gap-y-2 border-b-2 border-accent bg-panel-head px-5 py-3">
          <h1 id="settings-title" className="font-pixel mr-auto flex items-center gap-3 text-lg uppercase">
            <SettingsIcon name="gear" />
            {t('nav.settings')}
          </h1>
          {isTauri() && (
            <button
              type="button"
              disabled={folder.isPending}
              onClick={() => folder.mutate()}
              className="font-pixel flex min-h-10 items-center gap-2 px-3 text-xs text-accent uppercase hover:underline disabled:opacity-50"
            >
              <SettingsIcon name="folder" size={12} />
              {t('settings.openFolder')}
            </button>
          )}
          <button
            type="button"
            aria-label={t('settings.close')}
            title={t('settings.close')}
            onClick={() => go(previous === 'owner' && !owner ? 'home' : previous)}
            className="flex size-10 items-center justify-center bg-panel-active hover:brightness-125"
          >
            <SettingsIcon name="close" size={12} />
          </button>
        </header>
        {folder.error != null && (
          <p role="alert" className="border-b border-border px-5 py-3 text-sm text-danger">
            {errText(folder.error)}
          </p>
        )}

        {/* Mit wenig Platz (kleines Fenster, große Schrift) steht alles untereinander und rollt zusammen. */}
        <div className="dbl-scroll relative min-h-0 flex-1 overflow-auto @[44rem]:flex @[44rem]:overflow-hidden">
          <div className="dbl-scroll relative flex flex-col gap-3 border-b border-border p-4 @[44rem]:w-72 @[44rem]:shrink-0 @[44rem]:overflow-auto @[44rem]:border-r @[44rem]:border-b-0">
            <div role="search" className="relative">
              <SettingsIcon name="search" size={12} className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-text-muted" />
              <input
                ref={searchField}
                aria-label={t('settings.search')}
                placeholder={t('settings.searchPlaceholder')}
                value={query}
                spellCheck={false}
                autoComplete="off"
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => e.key === 'Escape' && setQuery('')}
                className="min-h-11 w-full border border-border bg-bg pr-11 pl-9 text-text placeholder:text-text-muted"
              />
              {query && (
                <button
                  type="button"
                  aria-label={t('settings.searchClear')}
                  onClick={() => {
                    setQuery('');
                    searchField.current?.focus();
                  }}
                  className="absolute inset-y-0 right-0 flex w-11 items-center justify-center text-text-muted hover:text-text"
                >
                  <SettingsIcon name="close" size={12} />
                </button>
              )}
            </div>
            <p role="status" className="text-sm text-text-muted empty:hidden">
              {searching && (found.length > 0 ? t('settings.searchCount', { n: found.length }) : t('settings.searchNone'))}
            </p>
            <nav aria-label={t('settings.areas')}>
              <ul className="flex flex-wrap gap-1 @[44rem]:flex-col @[44rem]:flex-nowrap">
                {areas.map(({ id, icon, title, sections, open }) => (
                  <li key={id}>
                    <button
                      type="button"
                      aria-current={open && !searching ? 'page' : undefined}
                      onClick={() => {
                        setQuery('');
                        setCategory(id);
                      }}
                      className={`font-pixel flex min-h-11 w-full items-center gap-3 px-3 py-2 text-left text-sm uppercase ${
                        open ? 'bg-panel-active text-text' : 'text-text-muted hover:text-text'
                      }`}
                    >
                      <SettingsIcon name={icon} className={open ? 'text-accent' : ''} />
                      <span className="min-w-0">{t(title)}</span>
                    </button>
                    {open && sections.length > 1 && (
                      <ul className="my-1 ml-6 hidden border-l border-border @[44rem]:block">
                        {sections.map((section) => (
                          <li key={section}>
                            <button
                              type="button"
                              aria-current={section === current ? 'location' : undefined}
                              onClick={() => jump(section)}
                              className={`font-pixel -ml-px w-full border-l-2 py-2 pr-2 pl-4 text-left text-xs uppercase ${
                                section === current ? 'border-accent text-text' : 'border-transparent text-text-muted hover:text-text'
                              }`}
                            >
                              {t(SECTIONS[section].title)}
                            </button>
                          </li>
                        ))}
                      </ul>
                    )}
                  </li>
                ))}
              </ul>
            </nav>
          </div>

          <div
            ref={content}
            onScroll={onScroll}
            onWheel={byHand}
            onPointerDown={byHand}
            onTouchMove={byHand}
            onKeyDown={byHand}
            className="dbl-scroll relative flex min-w-0 flex-1 flex-col gap-8 scroll-smooth p-6 @[44rem]:overflow-auto"
          >
            {shown.map((id) => {
              const Content = CONTENT[id];
              return <Content key={id} />;
            })}
          </div>
        </div>
      </section>
    </div>
  );
}
