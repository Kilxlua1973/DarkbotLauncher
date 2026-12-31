// Alle Profile: suchen, sortieren, filtern, spielen, anlegen, importieren. Rechts die Gruppen.
import { useState } from 'react';
import { DownloadStatus } from '../components/DownloadStatus';
import { useGameErrorText } from '../components/gameText';
import { Header } from '../components/Header';
import { Icon } from '../components/Icon';
import { GroupColumn, GroupPick, useDarkCraftStart } from '../components/profiles/Groups';
import { ImportDialog } from '../components/profiles/ImportDialog';
import { NewProfileDialog } from '../components/profiles/NewProfile';
import { ProfileRow } from '../components/profiles/ProfileRow';
import { ProfileSettingsDialog } from '../components/profiles/ProfileSettings';
import { useProfileActions, useProfiles } from '../components/profiles/useProfiles';
import { Alert, Pick, SearchField, Waiting } from '../components/ui';
import { useFileDrop } from '../components/useFileDrop';
import { useNow } from '../components/useNow';
import { useT } from '../i18n';
import { LOADER_NAMES } from '../lib/game';
import { arrange, byVersion, SORTS, type Sort } from '../lib/profiles';
import { isTauri } from '../lib/tauri';
import { useDownloads } from '../stores/downloads';
import { useGame } from '../stores/game';
import { useImporter } from '../stores/importer';
import { useListFilter } from '../stores/listFilter';

export function Profiles() {
  const t = useT();
  const errText = useGameErrorText();
  const list = useProfiles();
  const filter = useListFilter();
  const now = useNow(30);
  const problem = useGame((s) => s.problem);
  const importing = useImporter((s) => s.running);
  const loads = useDownloads((s) => s.instance === null && (s.running || s.error != null || s.cancelled));
  const [open, setOpen] = useState<'new' | 'import' | null>(null);
  const [settings, setSettings] = useState<string | null>(null);
  const { importFile } = useProfileActions();
  const over = useFileDrop((paths) => void (paths[0] && importFile(paths[0])), open === null && settings === null);

  if (!isTauri()) {
    return (
      <>
        <Header title={t('nav.instances')} />
        <p className="p-6 text-text-muted">{t('instances.desktopOnly')}</p>
      </>
    );
  }
  const all = list.data?.instances ?? [];
  const shown = arrange(all, filter);
  const versions = [...new Set(all.map((p) => p.minecraft))].sort(byVersion);
  const loaders = [...new Set(all.map((p) => p.loader))].sort();
  const latest = all.length > 1 ? all.reduce((a, b) => ((b.lastPlayedAt ?? 0) > (a.lastPlayedAt ?? 0) ? b : a)) : null;
  const filtered = filter.query.trim() !== '' || filter.version !== '' || filter.loader !== '' || filter.group !== 'all';
  const reset = () => filter.set({ query: '', version: '', loader: '', group: 'all' });

  return (
    <>
      <Header title={t('nav.instances')} />
      <div className="flex min-h-0 flex-1">
        <section aria-label={t('nav.instances')} className={`dbl-scroll relative min-w-0 flex-1 overflow-y-auto px-6 py-4 ${over ? 'dbl-drop--over' : ''}`}>
          <div className="flex flex-wrap items-center gap-2">
            <SearchField label={t('profiles.search')} value={filter.query} onChange={(query) => filter.set({ query })} className="min-w-56 flex-1" />
            <button type="button" onClick={() => setOpen('new')} className="dbl-btn dbl-btn--big dbl-btn--glow">
              <Icon name="plus" size={13} />
              {t('profiles.new')}
            </button>
            <button type="button" onClick={() => setOpen('import')} className="dbl-btn dbl-btn--second dbl-btn--big">
              <Icon name="import" size={13} />
              {t('profiles.import')}
            </button>
          </div>
          <div className="mt-3 flex flex-wrap items-center gap-2">
            <Pick label={t('profiles.sort')} value={filter.sort} onChange={(e) => filter.set({ sort: e.target.value as Sort })}>
              {SORTS.map((s) => (
                <option key={s} value={s}>
                  {t(`profiles.sort.${s}`)}
                </option>
              ))}
            </Pick>
            <Pick label={t('instances.version')} value={filter.version} onChange={(e) => filter.set({ version: e.target.value })}>
              <option value="">{t('group.all')}</option>
              {versions.map((v) => (
                <option key={v}>{v}</option>
              ))}
            </Pick>
            <Pick label={t('profiles.loader')} value={filter.loader} onChange={(e) => filter.set({ loader: e.target.value })}>
              <option value="">{t('group.all')}</option>
              {loaders.map((l) => (
                <option key={l} value={l}>
                  {l === 'vanilla' ? 'Vanilla' : (LOADER_NAMES[l] ?? l)}
                </option>
              ))}
            </Pick>
            {/* Ohne Platz für die Spalte rechts steht hier, was sonst dort ist. */}
            <div className="flex flex-wrap items-center gap-2 @[60rem]/main:hidden">
              <GroupPick profiles={all} />
              <DarkCraftButton />
            </div>
            <p role="status" className="ml-auto text-sm text-text-muted">
              {list.data && t(shown.length === 1 ? 'profiles.countOne' : 'profiles.count', { n: shown.length })}
            </p>
          </div>

          {problem != null && (
            <p role="alert" className="mt-3 text-sm text-danger">
              {errText(problem)}{' '}
              <button type="button" onClick={() => useGame.setState({ problem: null })} className="underline">
                {t('instanceSettings.close')}
              </button>
            </p>
          )}
          {importing && open !== 'import' && (
            <p className="mt-3 text-sm text-text-muted">
              {t('profiles.importing')}{' '}
              <button type="button" onClick={() => setOpen('import')} className="dbl-link">
                {t('profiles.importShow')}
              </button>
            </p>
          )}
          {(list.data?.broken ?? 0) > 0 && <p className="mt-3 text-sm text-warning">{t('instances.broken', { count: list.data?.broken ?? 0 })}</p>}

          {/* Ein Modpack, das gerade erst zum Profil wird, hat noch keine eigene Zeile. */}
          {loads && (
            <div className="dbl-row mt-3.5 px-4 py-3">
              <DownloadStatus named />
            </div>
          )}
          <div className="mt-3.5">
            {list.isPending ? (
              <Waiting />
            ) : list.error ? (
              <Alert>{errText(list.error)}</Alert>
            ) : all.length === 0 ? (
              <Empty onNew={() => setOpen('new')} />
            ) : shown.length === 0 ? (
              <p className="py-8 text-center text-text-muted">
                {t('profiles.nothing')}{' '}
                <button type="button" onClick={reset} className="dbl-link">
                  {t('profiles.showAll')}
                </button>
              </p>
            ) : (
              <ul className="grid grid-cols-1 gap-2">
                {shown.map((p) => (
                  <ProfileRow key={p.id} profile={p} now={now} marked={p.id === latest?.id && Boolean(latest.lastPlayedAt)} onSettings={() => setSettings(p.id)} />
                ))}
              </ul>
            )}
            {filtered && shown.length > 0 && shown.length < all.length && (
              <p className="mt-3 text-center text-sm">
                <button type="button" onClick={reset} className="dbl-link text-text-muted">
                  {t('profiles.showAll')}
                </button>
              </p>
            )}
          </div>
        </section>
        <GroupColumn profiles={all} />
      </div>
      {open === 'new' && <NewProfileDialog profiles={all} onClose={() => setOpen(null)} />}
      {open === 'import' && (
        <ImportDialog profiles={all} onClose={() => setOpen(null)} />
      )}
      {settings !== null && <ProfileSettingsDialog id={settings} onClose={() => setSettings(null)} />}
    </>
  );
}

function DarkCraftButton() {
  const { disabled, start } = useDarkCraftStart();
  return (
    <button type="button" disabled={disabled} onClick={start} className="dbl-btn dbl-btn--small">
      <Icon name="moon" size={12} />
      DarkCraft
    </button>
  );
}

function Empty({ onNew }: { onNew: () => void }) {
  const t = useT();
  return (
    <div className="dbl-row flex flex-col items-center gap-3 px-6 py-12 text-center">
      <Icon name="grid" size={36} className="text-accent" />
      <p className="dbl-px">{t('profiles.emptyTitle')}</p>
      <p className="max-w-md text-text-muted">{t('instances.empty')}</p>
      <button type="button" onClick={onNew} className="dbl-btn dbl-btn--big">
        <Icon name="plus" size={13} />
        {t('profiles.new')}
      </button>
    </div>
  );
}
