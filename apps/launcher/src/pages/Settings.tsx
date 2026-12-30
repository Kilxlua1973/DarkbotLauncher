// Einstellungen (Grundstock): Theme, Sprache, Barrierefreiheit, Java, Über.
import { useQuery } from '@tanstack/react-query';
import { JavaSettings } from '../components/JavaSettings';
import { LauncherSettingsSections } from '../components/LauncherSettings';
import { StorageSettings } from '../components/StorageSettings';
import { showTutorialAgain } from '../components/FirstRun';
import { useT } from '../i18n';
import { getAppInfo } from '../lib/tauri';
import { useSettings, type Language } from '../stores/settings';
import { BUILTIN_THEMES, THEME_ORDER, resolveTheme } from '../theme/themes';

export function Settings() {
  const t = useT();
  const s = useSettings();
  const info = useQuery({ queryKey: ['appInfo'], queryFn: getAppInfo, staleTime: Infinity });

  return (
    <section className="relative flex h-full flex-col gap-8 overflow-auto p-10">
      <h1 className="font-pixel text-3xl text-text">{t('nav.settings')}</h1>

      <fieldset className="flex flex-col gap-3">
        <legend className="font-pixel mb-3 text-lg text-text">{t('settings.theme')}</legend>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-3" role="radiogroup" aria-label={t('settings.theme')}>
          {THEME_ORDER.map((id) => {
            const preview = resolveTheme(id, true);
            const name = id === 'system' ? t('theme.system') : (BUILTIN_THEMES[id]?.name[s.language] ?? id);
            const active = s.themeId === id;
            return (
              <button
                key={id}
                type="button"
                role="radio"
                aria-checked={active}
                onClick={() => s.setTheme(id)}
                className={`flex flex-col gap-2 rounded-dbl border-2 p-3 text-left transition-colors ${
                  active ? 'border-primary' : 'border-border hover:border-text-muted'
                }`}
              >
                <span className="flex h-10 overflow-hidden rounded" aria-hidden="true">
                  {(['background', 'surface', 'primary', 'accent'] as const).map((c) => (
                    <span key={c} className="flex-1" style={{ background: preview.colors[c] }} />
                  ))}
                </span>
                <span className="text-sm text-text">{name}</span>
              </button>
            );
          })}
        </div>
      </fieldset>

      <fieldset className="flex flex-col gap-3">
        <legend className="font-pixel mb-3 text-lg text-text">{t('settings.language')}</legend>
        <select
          aria-label={t('settings.language')}
          value={s.language}
          onChange={(e) => s.setLanguage(e.target.value as Language)}
          className="w-48 rounded-dbl border border-border bg-surface px-3 py-2 text-text"
        >
          <option value="de">Deutsch</option>
          <option value="en">English</option>
        </select>
      </fieldset>

      <fieldset className="flex flex-col gap-3">
        <legend className="font-pixel mb-3 text-lg text-text">{t('settings.accessibility')}</legend>
        <label className="flex items-center gap-3 text-text">
          <input type="checkbox" checked={s.highContrast} onChange={(e) => s.setHighContrast(e.target.checked)} />
          {t('settings.highContrast')}
        </label>
        <label className="flex items-center gap-3 text-text">
          <input type="checkbox" checked={s.reducedMotion} onChange={(e) => s.setReducedMotion(e.target.checked)} />
          {t('settings.reducedMotion')}
        </label>
        <label className="flex items-center gap-3 text-text">
          {t('settings.fontScale')}
          <input
            type="range"
            min={0.8}
            max={1.6}
            step={0.1}
            value={s.fontScale}
            onChange={(e) => s.setFontScale(Number(e.target.value))}
          />
          <span className="tabular-nums text-text-muted">{Math.round(s.fontScale * 100)} %</span>
        </label>
      </fieldset>

      <LauncherSettingsSections />

      <JavaSettings />

      <StorageSettings />

      <section className="rounded-dbl border border-border bg-surface p-6">
        <h2 className="font-pixel mb-2 text-lg text-text">{t('settings.about')}</h2>
        <p className="text-text">
          {info.data?.name ?? 'Darkbot Launcher'} · {t('settings.version')} {info.data?.version ?? '…'}
        </p>
        <p className="mt-2 text-sm text-text-muted">{info.data?.legalNotice}</p>
        <button type="button" onClick={showTutorialAgain} className="mt-3 text-sm text-text-muted underline">
          {t('tutorial.again')}
        </button>
      </section>
    </section>
  );
}
