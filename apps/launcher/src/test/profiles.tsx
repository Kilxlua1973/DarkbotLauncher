// Gemeinsames für Tests rund um Profile: ein Profil, ein angemeldetes Konto und eine Seite mit Meldungen.
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render } from '@testing-library/react';
import type { ReactNode } from 'react';
import { Toasts } from '../components/Toasts';
import type { InstanceView } from '../lib/game';
import { useDownloads } from '../stores/downloads';
import { useGame } from '../stores/game';
import { useImporter } from '../stores/importer';
import { useListFilter } from '../stores/listFilter';
import { useNav } from '../stores/navigation';
import { useNotices } from '../stores/notices';
import { usePlayer } from '../stores/player';
import { useSettings } from '../stores/settings';
import type { Answers } from './darkbot';

export const profile = (name: string, more: Partial<InstanceView> = {}): InstanceView => ({
  id: `${name}-id`,
  name,
  minecraft: '26.4.1',
  loader: 'vanilla',
  favorite: false,
  group: null,
  lastPlayedAt: null,
  playtimeSecs: 0,
  running: false,
  ...more,
});

export const ACCOUNT = { id: 'a', mcUuid: 'u', name: 'DB_Tester', skinUrl: null, skinModel: 'classic', capeUrl: null, status: 'ready', active: true, lastVerifiedAt: 1, canPlayOffline: true };

/** Ein Rust, das diese Profile kennt. `list` darf sich im Test noch ändern. */
export function answers(list: InstanceView[], more: Answers = {}): Answers {
  return {
    // Kopien: Rust schickt jedes Mal neue Daten, sonst sähe niemand eine Änderung.
    instances_list: () => ({ instances: list.map((p) => ({ ...p })), broken: 0 }),
    accounts_list: { persistent: true, desktop: true, accounts: [ACCOUNT] },
    instance_needs_files: false,
    instance_install: { version: '26.4.1', javaMajor: 25, downloaded: 9, skipped: 1, bytes: 200 },
    game_launch: null,
    versions_list: { latestRelease: '26.4.1', versions: ['26.4.1', '1.21.10', '1.12.2'].map((id) => ({ id, kind: 'release', releaseTime: '' })) },
    ...more,
  };
}

export function resetStores() {
  useSettings.setState({ language: 'de' });
  useNav.setState({ page: 'instances', profile: null, tab: 'mods', past: [], future: [] });
  useGame.setState({ slots: {}, reveal: null, problem: null });
  useDownloads.setState({ running: false, version: null, instance: null, progress: null, result: null, error: null, cancelled: false, stop: false });
  usePlayer.setState({ pending: null, error: null });
  useImporter.setState({ running: false, cancelling: false, progress: null, result: null, filesReady: false, error: null });
  useNotices.setState({ list: [], shown: [], unread: 0 });
  useListFilter.setState(useListFilter.getInitialState());
}

/** Zeichnet eine Seite mit den Meldungen unten im Fenster. */
export function show(ui: ReactNode, client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } })) {
  return {
    client,
    ...render(
      <QueryClientProvider client={client}>
        {ui}
        <Toasts />
      </QueryClientProvider>,
    ),
  };
}
