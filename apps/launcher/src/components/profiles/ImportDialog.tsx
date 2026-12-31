// Importieren: eine Datei (Modpack oder eigenes Profil) oder Profile aus einem anderen Launcher.
import { open } from '@tauri-apps/plugin-dialog';
import { useState } from 'react';
import { useT } from '../../i18n';
import type { InstanceView } from '../../lib/game';
import { useDownloads } from '../../stores/downloads';
import { useImporter } from '../../stores/importer';
import { Icon } from '../Icon';
import { ImportLaunchers } from '../ImportLaunchers';
import { Dialog } from '../ui';
import { useFileDrop } from '../useFileDrop';
import { useProfileActions } from './useProfiles';

export function ImportDialog({ profiles, onClose }: { profiles: InstanceView[]; onClose: () => void }) {
  const t = useT();
  const { importFile } = useProfileActions();
  const loading = useDownloads((s) => s.running);
  const imp = useImporter();
  const [launchers, setLaunchers] = useState(false);
  // Ein Import läuft auch bei geschlossenem Fenster weiter. Danach stehen Fortschritt und Ergebnis wieder hier.
  const shown = launchers || imp.running || imp.result != null || imp.error != null;
  const take = (path: string | undefined) => {
    if (!path || loading) return;
    onClose();
    void importFile(path);
  };
  const over = useFileDrop((paths) => take(paths[0]));
  const pick = async () => {
    const path = await open({ multiple: false, directory: false, filters: [{ name: t('import.files'), extensions: ['mrpack', 'zip'] }] });
    if (typeof path === 'string') take(path);
  };
  const close = () => {
    if (!imp.running) useImporter.setState({ result: null, error: null });
    onClose();
  };
  return (
    <Dialog title={t('profiles.importTitle')} onClose={close} width={620}>
      <div className={`dbl-drop flex flex-wrap items-center gap-4 p-5 ${over ? 'dbl-drop--over' : ''}`}>
        <Icon name="import" size={30} className="text-accent" />
        <div className="min-w-56 flex-1">
          <p className="dbl-px">{t('import.dropTitle')}</p>
          <p className="text-sm text-text-muted">{t('import.dropText')}</p>
        </div>
        <button type="button" disabled={loading} onClick={() => void pick()} className="dbl-btn">
          {t('import.choose')}
        </button>
      </div>
      {loading && <p className="text-sm text-text-muted">{t('instances.waitDownload')}</p>}
      {shown ? (
        <ImportLaunchers instances={profiles} />
      ) : (
        <div className="dbl-drop flex flex-wrap items-center gap-4 border-solid p-5">
          <Icon name="folder" size={30} className="text-text-muted" />
          <div className="min-w-56 flex-1">
            <p className="dbl-px">{t('import.open')}</p>
            <p className="text-sm text-text-muted">{t('import.openText')}</p>
          </div>
          <button type="button" onClick={() => setLaunchers(true)} className="dbl-btn dbl-btn--second">
            {t('import.search')}
          </button>
        </div>
      )}
    </Dialog>
  );
}
