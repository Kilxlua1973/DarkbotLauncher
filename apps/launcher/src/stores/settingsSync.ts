// Keeps the display settings (language, theme, accent color, accessibility) in settings.json, so they
// survive a reinstall and are the same for the tray. The browser storage stays as a quick
// first value (no flash at start).
import { getSettings, settingsFileExisted, updateSettings } from '../lib/settings';
import { isTauri } from '../lib/tauri';
import { useSettings } from './settings';

let started = false;
let unsubscribe: (() => void) | undefined;

export async function startSettingsSync(): Promise<void> {
  if (started || !isTauri()) return;
  started = true;
  const push = (now: ReturnType<typeof useSettings.getState>) =>
    updateSettings({
      language: now.language,
      theme: now.themeId,
      accentColor: now.accentColor,
      appearance: now.appearance,
      accessibility: { highContrast: now.highContrast, reducedMotion: now.reducedMotion, fontScale: now.fontScale },
    }).catch(() => undefined);
  try {
    // First start with settings.json: the values chosen before (browser storage) are taken over.
    const existed = await settingsFileExisted();
    const s = existed ? await getSettings() : null;
    if (!existed) void push(useSettings.getState());
    if (s) {
      const st = useSettings.getState();
      st.setLanguage(s.language);
      st.setTheme(s.theme);
      st.setAccentColor(s.accentColor);
      st.setHighContrast(s.accessibility.highContrast);
      st.setReducedMotion(s.accessibility.reducedMotion);
      st.setFontScale(s.accessibility.fontScale);
      st.setAppearance(s.appearance);
    }
  } catch {
    // Not reachable: the browser values stay.
  }
  unsubscribe = useSettings.subscribe((now, before) => {
    if (
      now.language === before.language &&
      now.themeId === before.themeId &&
      now.accentColor === before.accentColor &&
      now.highContrast === before.highContrast &&
      now.reducedMotion === before.reducedMotion &&
      now.fontScale === before.fontScale &&
      now.appearance === before.appearance
    )
      return;
    void push(now);
  });
}

/** Tests only. */
export function resetSettingsSync() {
  started = false;
  unsubscribe?.();
}
