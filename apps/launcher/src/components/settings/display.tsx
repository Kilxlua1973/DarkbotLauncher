// Abschnitte, die das Aussehen betreffen: Sprache, Akzentfarbe, Theme, Barrierefreiheit.
import { open as pickFile } from '@tauri-apps/plugin-dialog';
import { useEffect, useId, useRef, useState } from 'react';
import { useT } from '../../i18n';
import { setBackground } from '../../lib/settings';
import { isTauri } from '../../lib/tauri';
import { EFFECTS, FONTS, useSettings, type Effect, type FontChoice, type Language } from '../../stores/settings';
import { ACCENT_PRESETS, contrast, withAccent } from '../../theme/accent';
import { BUILTIN_THEMES, THEME_ORDER, resolveTheme } from '../../theme/themes';
import { useSystemDark } from '../../theme/useSystemDark';
import { useProfileActions } from '../profiles/useProfiles';
import { ColorPicker } from './ColorPicker';
import { PanelButton, Row, Section, Select, SwitchRow } from './parts';
import { Flag, SettingsIcon } from './SettingsIcon';

export function LanguageSection() {
  const t = useT();
  const id = useId();
  const { language, setLanguage } = useSettings();
  return (
    <Section id="language">
      <Row label={t('settings.language')} hint={t('settings.languageRowHint')} hintId={`${id}-hint`} htmlFor={id}>
        <Select id={id} aria-describedby={`${id}-hint`} value={language} onChange={(e) => setLanguage(e.target.value as Language)} icon={<Flag language={language} />}>
          <option value="de">Deutsch</option>
          <option value="en">English</option>
        </Select>
      </Row>
    </Section>
  );
}

/** Der Haken auf einem Farbfeld, hell oder dunkel, je nachdem was man besser sieht. */
const tickColor = (hex: string) => (contrast(hex, '#FFFFFF') >= 3 ? '#FFFFFF' : '#000000');

// peer-focus, nicht peer-focus-visible: WebKit nimmt den Rahmen nach der ersten Pfeiltaste sonst wieder weg.
const SWATCH = 'flex size-11 items-center justify-center border border-black/40 peer-checked:outline-2 peer-checked:outline-text peer-focus:outline-2 peer-focus:outline-offset-4 peer-focus:outline-accent';

export function AccentSection() {
  const t = useT();
  const group = useId();
  const [picking, setPicking] = useState(false);
  const { accentColor, setAccentColor, themeId } = useSettings();
  const { colors } = resolveTheme(themeId, useSystemDark());
  const now = accentColor ?? colors.primary;
  const custom = accentColor !== null && !ACCENT_PRESETS.some((p) => p.hex === accentColor);

  return (
    <Section id="accent">
      <div className="flex flex-wrap items-center gap-5 py-4">
        <div role="radiogroup" aria-label={t('settings.accent')} className="flex min-w-0 flex-[1_1_20rem] flex-wrap gap-2.5">
          <label className="relative cursor-pointer" title={t('settings.accentTheme')}>
            <input type="radio" name={group} aria-label={t('settings.accentTheme')} checked={accentColor === null} onChange={() => setAccentColor(null)} className="peer sr-only" />
            <span className={SWATCH} style={{ background: `linear-gradient(135deg, ${colors.primary} 50%, ${colors.accent} 50%)` }}>
              {accentColor === null && <Tick color={tickColor(colors.primary)} />}
            </span>
          </label>
          {ACCENT_PRESETS.map(({ hex, name }) => (
            <label key={hex} className="relative cursor-pointer" title={t(name)}>
              <input type="radio" name={group} aria-label={t(name)} checked={accentColor === hex} onChange={() => setAccentColor(hex)} className="peer sr-only" />
              <span className={SWATCH} style={{ background: hex }}>
                {accentColor === hex && <Tick color={tickColor(hex)} />}
              </span>
            </label>
          ))}
        </div>
        <button
          type="button"
          aria-haspopup="dialog"
          onClick={() => setPicking(true)}
          className={`flex min-h-16 items-center gap-3 border-2 px-4 py-2 text-left hover:bg-panel-active ${custom ? 'border-solid border-text' : 'border-dashed border-border'}`}
        >
          <span className="flex size-9 items-center justify-center border border-black/40" style={{ background: now }} aria-hidden="true">
            {custom && <Tick color={tickColor(now)} />}
          </span>
          <span className="text-sm">
            <span className="block text-text">{t('settings.accentCustom')}</span>
            <span className="block text-text-muted">{now.toUpperCase()}</span>
          </span>
          <SettingsIcon name="pipette" className="text-text-muted" />
        </button>
      </div>
      {picking && (
        <ColorPicker
          color={now}
          onClose={() => setPicking(false)}
          onApply={(hex) => {
            setAccentColor(hex);
            setPicking(false);
          }}
        />
      )}
    </Section>
  );
}

function Tick({ color }: { color: string }) {
  return (
    <span style={{ color }}>
      <SettingsIcon name="check" />
    </span>
  );
}

export function ThemeSection() {
  const t = useT();
  const group = useId();
  const { themeId, setTheme, language, accentColor, setAccentColor } = useSettings();
  return (
    <Section id="theme">
      <div role="radiogroup" aria-label={t('settings.theme')} className="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-3 py-4">
        {THEME_ORDER.map((id) => {
          const theme = resolveTheme(id, true);
          const { colors } = accentColor ? withAccent(theme, accentColor) : theme;
          const name = id === 'system' ? t('theme.system') : (BUILTIN_THEMES[id]?.name[language] ?? id);
          return (
            <label key={id} className="relative cursor-pointer">
              <input type="radio" name={group} aria-label={name} checked={themeId === id} onChange={() => setTheme(id)} className="peer sr-only" />
              <span className="flex flex-col gap-2 border-2 border-border p-3 peer-checked:border-accent peer-checked:bg-panel-active peer-focus:outline-2 peer-focus:outline-offset-2 peer-focus:outline-accent hover:border-text-muted">
                <span className="flex h-10 overflow-hidden border border-border" aria-hidden="true">
                  {(['background', 'surface', 'primary', 'accent'] as const).map((role) => (
                    <span key={role} className="flex-1" style={{ background: colors[role] }} />
                  ))}
                </span>
                <span className="text-sm text-text">{name}</span>
              </span>
            </label>
          );
        })}
      </div>
      {accentColor && (
        <p className="text-sm text-text-muted">
          {t('settings.accentEverywhere')}{' '}
          <button type="button" onClick={() => setAccentColor(null)} className="text-text underline">
            {t('settings.accentReset')}
          </button>
        </p>
      )}
    </Section>
  );
}

/** Schrift, eigenes Bild und Bewegung. */
export function LookSection() {
  const t = useT();
  const id = useId();
  const { run } = useProfileActions();
  const { appearance: look, setAppearance } = useSettings();
  const [own, setOwn] = useState(look.ownFont);
  useEffect(() => setOwn(look.ownFont), [look.ownFont]);
  const pickBackground = () =>
    run(async () => {
      const path = await pickFile({ filters: [{ name: t('settings.pictures'), extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'] }] });
      if (path) setAppearance({ background: await setBackground(path) });
    });
  return (
    <Section id="look">
      <Row label={t('settings.font')} hint={t('settings.fontHint')} hintId={`${id}-font-hint`} htmlFor={`${id}-font`}>
        <Select id={`${id}-font`} aria-describedby={`${id}-font-hint`} value={look.font} onChange={(e) => setAppearance({ font: e.target.value as FontChoice })}>
          {FONTS.map((f) => (
            <option key={f} value={f}>
              {t(`settings.font.${f}`)}
            </option>
          ))}
        </Select>
      </Row>
      {look.font === 'own' && (
        <Row label={t('settings.ownFont')} hint={t('settings.ownFontHint')} hintId={`${id}-own-hint`} htmlFor={`${id}-own`}>
          <input
            id={`${id}-own`}
            value={own}
            maxLength={64}
            spellCheck={false}
            autoComplete="off"
            aria-describedby={`${id}-own-hint`}
            onChange={(e) => setOwn(e.target.value)}
            onBlur={() => setAppearance({ ownFont: own })}
            onKeyDown={(e) => e.key === 'Enter' && setAppearance({ ownFont: own })}
            className="dbl-input max-w-64"
          />
        </Row>
      )}
      <Row label={t('settings.background')} hint={t(look.background ? 'settings.backgroundOwn' : 'settings.backgroundHint')}>
        {isTauri() && (
          <span className="flex flex-wrap gap-2">
            {look.background && (
              <PanelButton icon={<SettingsIcon name="close" size={12} />} onClick={() => setAppearance({ background: '' })}>
                {t('settings.backgroundReset')}
              </PanelButton>
            )}
            <PanelButton icon={<SettingsIcon name="folder" size={12} />} onClick={() => void pickBackground()}>
              {t('settings.backgroundPick')}
            </PanelButton>
          </span>
        )}
      </Row>
      <Row label={t('settings.effect')} hint={t('settings.effectHint')} hintId={`${id}-effect-hint`} htmlFor={`${id}-effect`}>
        <Select id={`${id}-effect`} aria-describedby={`${id}-effect-hint`} value={look.effect} onChange={(e) => setAppearance({ effect: e.target.value as Effect })}>
          {EFFECTS.map((e) => (
            <option key={e} value={e}>
              {t(`settings.effect.${e}`)}
            </option>
          ))}
        </Select>
      </Row>
      <SwitchRow label={t('settings.figureMoves')} hint={t('settings.figureMovesHint')} checked={look.figureMoves} onChange={(figureMoves) => setAppearance({ figureMoves })} />
      <SwitchRow label={t('settings.sidebarLabels')} hint={t('settings.sidebarLabelsHint')} checked={look.sidebarLabels} onChange={(sidebarLabels) => setAppearance({ sidebarLabels })} />
    </Section>
  );
}

export function AccessibilitySection() {
  const t = useT();
  const s = useSettings();
  return (
    <Section id="accessibility">
      <SwitchRow label={t('settings.highContrast')} hint={t('settings.highContrastHint')} checked={s.highContrast} onChange={s.setHighContrast} />
      <SwitchRow label={t('settings.reducedMotion')} hint={t('settings.reducedMotionHint')} checked={s.reducedMotion} onChange={s.setReducedMotion} />
      <FontScale />
    </Section>
  );
}

/** Mit der Schrift ändern sich auch Breite und Lage des Reglers. Darum gilt sie erst beim Loslassen, sonst läuft er dem Zeiger davon. */
function FontScale() {
  const t = useT();
  const id = useId();
  const slider = useRef<HTMLInputElement>(null);
  const { fontScale, setFontScale } = useSettings();
  const [value, setValue] = useState(fontScale);
  useEffect(() => setValue(fontScale), [fontScale]);
  const commit = () => {
    if (value === fontScale) return;
    setFontScale(value);
    requestAnimationFrame(() => slider.current?.scrollIntoView({ block: 'nearest', behavior: 'instant' }));
  };
  const percent = `${Math.round(value * 100)} %`;
  return (
    <Row label={t('settings.fontScale')} hint={t('settings.fontScaleHint')} hintId={`${id}-hint`} htmlFor={id}>
      <span className="flex items-center gap-3">
        <input
          ref={slider}
          id={id}
          type="range"
          min={0.8}
          max={1.6}
          step={0.1}
          value={value}
          aria-describedby={`${id}-hint`}
          aria-valuetext={percent}
          onChange={(e) => setValue(Number(e.target.value))}
          onPointerUp={commit}
          onKeyUp={commit}
          onBlur={commit}
          className="dbl-range"
        />
        <span className="w-12 text-right text-sm tabular-nums text-text">{percent}</span>
      </span>
    </Row>
  );
}
