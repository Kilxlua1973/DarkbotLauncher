import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useMemo, useState } from 'react';
import { ACCOUNTS_KEY } from './components/AccountMenu';
import { LoginDialog } from './components/LoginDialog';
import { Sidebar } from './components/Sidebar';
import { SplashScreen } from './components/SplashScreen';
import { DarkBot } from './pages/DarkBot';
import { Home } from './pages/Home';
import { Instances } from './pages/Instances';
import { Placeholder } from './pages/Placeholder';
import { Settings } from './pages/Settings';
import { listenAuthEvents } from './lib/accounts';
import { darkbotData, darkbotState, listenDarkbotEvents } from './lib/darkbot';
import { listenImportEvents } from './lib/importer';
import { onFinished, onProgress } from './lib/versions';
import { endedBadly, failedStart, INSTANCES_KEY, listenGameEvents, runningGames } from './lib/game';
import { useGame } from './stores/game';
import { startSettingsSync } from './stores/settingsSync';
import { UpdateBanner } from './components/UpdateBanner';
import { FirstRun } from './components/FirstRun';
import { useAuth } from './stores/auth';
import { isTauri } from './lib/tauri';
import { useDarkbotLogin } from './stores/darkbotLogin';
import { useDownloads } from './stores/downloads';
import { useImporter } from './stores/importer';
import { useNav } from './stores/navigation';
import { isOwner, useSession } from './stores/session';
import { useSettings } from './stores/settings';
import { applyTheme } from './theme/applyTheme';
import { resolveTheme } from './theme/themes';

/** Folgt dem hell/dunkel-Modus des Betriebssystems (für das Theme „System“). */
function useSystemDark(): boolean {
  // Einmal erzeugen, sonst würde der Effekt bei jedem Neuzeichnen neu angemeldet.
  const query = useMemo(
    () => (typeof window !== 'undefined' && window.matchMedia ? window.matchMedia('(prefers-color-scheme: dark)') : null),
    [],
  );
  const [dark, setDark] = useState(query?.matches ?? true);
  useEffect(() => {
    if (!query) return;
    const onChange = (e: MediaQueryListEvent) => setDark(e.matches);
    query.addEventListener('change', onChange);
    return () => query.removeEventListener('change', onChange);
  }, [query]);
  return dark;
}

/** Download-Fortschritt aus Rust einmal für die ganze App empfangen. */
function useDownloadEvents() {
  const setProgress = useDownloads((s) => s.setProgress);
  const finished = useDownloads((s) => s.finished);
  const qc = useQueryClient();
  useEffect(() => {
    if (!isTauri()) return;
    const stops: (() => void)[] = [];
    let alive = true;
    const keep = (fn: () => void) => {
      if (alive) stops.push(fn);
      else fn();
    };
    void onProgress((p) => alive && setProgress(p)).then(keep);
    void onFinished(() => {
      if (!alive) return;
      finished();
      // A new Java may have been installed: refresh the list in the settings.
      void qc.invalidateQueries({ queryKey: ['java'] });
    }).then(keep);
    return () => {
      alive = false;
      stops.forEach((fn) => fn());
    };
  }, [setProgress, finished, qc]);
}

/** A start from the tray or a shortcut failed: open the page that tells why and can help. */
function showFailedStart() {
  failedStart()
    .then((f) => {
      if (!f) return;
      useGame.getState().showError(f.instanceId, f.error);
      useNav.getState().go('instances');
    })
    .catch(() => undefined);
}

/** Game events from Rust (log, status, end), once for the whole app. */
function useGameEvents() {
  const qc = useQueryClient();
  useEffect(() => {
    if (!isTauri()) return;
    let stop: (() => void) | undefined;
    let alive = true;
    const g = useGame.getState;
    void listenGameEvents({
      log: (e) => alive && g().onLog(e.instanceId, e.lines),
      status: (e) => alive && g().onStatus(e.instanceId, e.status, e.offline),
      exited: (e) => {
        if (!alive) return;
        g().onExited(e);
        // The window comes back for this (see on_game_ended): with the page that tells why.
        if (endedBadly(e)) useNav.getState().go('instances');
      },
      startFailed: showFailedStart,
      instancesChanged: () => void qc.invalidateQueries({ queryKey: INSTANCES_KEY }),
    }).then((fn) => {
      if (alive) stop = fn;
      else fn();
      // After a reload of the window: which games are still running? Asked only once the
      // listeners are there, so an end in between is not lost.
      runningGames()
        .then((ids) => alive && g().markRunning(ids))
        .catch(() => undefined);
      // Started by a shortcut, that can have failed before this page was there.
      showFailedStart();
    });
    return () => {
      alive = false;
      stop?.();
    };
  }, [qc]);
}

/** Progress and result of an import from other launchers, once for the whole app. */
function useImportEvents() {
  useEffect(() => {
    if (!isTauri()) return;
    const { onProgress: progress, onFinished: finished } = useImporter.getState();
    let stop: (() => void) | undefined;
    let alive = true;
    void listenImportEvents({ progress, finished }).then((fn) => {
      if (alive) stop = fn;
      else fn();
    });
    return () => {
      alive = false;
      stop?.();
    };
  }, []);
}

/** Login events from Rust, once for the whole app. */
function useAuthEvents() {
  const qc = useQueryClient();
  useEffect(() => {
    if (!isTauri()) return;
    const s = useAuth.getState();
    const refresh = () => void qc.invalidateQueries({ queryKey: ACCOUNTS_KEY });
    let stop: (() => void) | undefined;
    let alive = true;
    void listenAuthEvents({
      progress: (e) => s.onProgress(e.attemptId, e.step),
      url: (e) => s.onUrl(e.attemptId, e.url),
      browserFailed: (e) => s.onBrowserFailed(e.attemptId),
      finished: (e) => {
        s.onFinished(e.attemptId, e.account);
        refresh();
      },
      failed: (e) => s.onFailed(e.attemptId, e),
      accountsChanged: refresh,
    }).then((fn) => {
      if (alive) stop = fn;
      else fn();
    });
    return () => {
      alive = false;
      stop?.();
    };
  }, [qc]);
}

/** Das DarkBot-Konto, einmal für die ganze App: Ereignisse aus Rust und die Rolle vom Server. */
function useDarkbot() {
  const qc = useQueryClient();
  const { data: state } = useQuery(darkbotState);

  useEffect(() => {
    if (!isTauri()) return;
    const refresh = () => void qc.invalidateQueries({ queryKey: darkbotState.queryKey });
    let stop: (() => void) | undefined;
    let alive = true;
    void listenDarkbotEvents({
      login: (update) => {
        if (!alive) return;
        useDarkbotLogin.getState().onStep(update);
        // Im Browser bestätigt: Das Fenster kommt nach vorn, und zwar mit der Seite, auf der es weitergeht.
        if (update.step.kind !== 'browser' && useDarkbotLogin.getState().attempt === update) useNav.getState().go('darkbot');
      },
      loginFailed: (id, problem) => alive && useDarkbotLogin.getState().onFailed(id, problem),
      changed: refresh,
    }).then((fn) => {
      if (!alive) return fn();
      stop = fn;
      // Erst jetzt geht nichts mehr verloren: Was vorher war, steht im Stand.
      refresh();
    });
    return () => {
      alive = false;
      stop?.();
    };
  }, [qc]);

  useEffect(() => useDarkbotLogin.getState().restore(state?.login ?? null), [state?.login]);

  // Nur was DarkBot in diesem Lauf bestätigt hat. Ohne Konto ist auch die Rolle weg.
  const role = state?.account ? (state.profile?.role ?? null) : null;
  useEffect(() => {
    useSession.getState().setConfirmedRole(role);
    if (!isOwner(role) && useNav.getState().page === 'owner') useNav.getState().go('home');
  }, [role]);

  // Nach dem Abmelden oder einem Wechsel bleibt nichts vom vorigen Konto im Speicher.
  const { username, signedInAt } = state?.account ?? {};
  useEffect(() => {
    if (!username || !signedInAt) return;
    return () => qc.removeQueries({ queryKey: darkbotData({ username, signedInAt }) });
  }, [qc, username, signedInAt]);
}

export function useAppliedTheme() {
  const { themeId, highContrast, fontScale, reducedMotion, language } = useSettings();
  const systemDark = useSystemDark();
  useEffect(() => {
    applyTheme(resolveTheme(themeId, systemDark), { highContrast, fontScale, reducedMotion });
    document.documentElement.lang = language;
  }, [themeId, systemDark, highContrast, fontScale, reducedMotion, language]);
}

interface AppProps {
  /** Mindestdauer des Ladebildschirms in ms (Tests: 0). */
  splashMs?: number;
}

export function App({ splashMs = 900 }: AppProps) {
  useAppliedTheme();
  useDownloadEvents();
  useAuthEvents();
  useGameEvents();
  useImportEvents();
  useDarkbot();
  useEffect(() => {
    void startSettingsSync();
  }, []);
  const loginOpen = useAuth((s) => s.dialogOpen);
  const page = useNav((s) => s.page);
  const [phase, setPhase] = useState<'splash' | 'leaving' | 'ready'>(splashMs > 0 ? 'splash' : 'ready');

  useEffect(() => {
    if (splashMs <= 0) return;
    const a = setTimeout(() => setPhase('leaving'), splashMs);
    const b = setTimeout(() => setPhase('ready'), splashMs + 300);
    return () => {
      clearTimeout(a);
      clearTimeout(b);
    };
  }, [splashMs]);

  return (
    <>
      {phase !== 'ready' && <SplashScreen leaving={phase === 'leaving'} />}
      {loginOpen && <LoginDialog />}
      {phase === 'ready' && <FirstRun />}
      <div className="dbl-shell flex h-full bg-bg text-text">
        <Sidebar />
        <main className="flex min-w-0 flex-1 flex-col">
          <UpdateBanner />
          <div className="min-h-0 flex-1">
          {page === 'home' ? (
            <Home />
          ) : page === 'settings' ? (
            <Settings />
          ) : page === 'instances' ? (
            <Instances />
          ) : page === 'darkbot' ? (
            <DarkBot />
          ) : (
            <Placeholder page={page} />
          )}
          </div>
        </main>
      </div>
    </>
  );
}
