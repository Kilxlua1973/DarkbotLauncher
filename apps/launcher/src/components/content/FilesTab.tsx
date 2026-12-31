// Die Dateien eines Profils ansehen. Öffnen lässt sich nur ein Ordner, im Dateimanager des Systems.
import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useT } from '../../i18n';
import { listFiles, openFolder } from '../../lib/content';
import { formatBytes } from '../../lib/profiles';
import { useSettings } from '../../stores/settings';
import { useGameErrorText } from '../gameText';
import { Icon } from '../Icon';
import { useProfileActions } from '../profiles/useProfiles';
import { Alert, Waiting } from '../ui';

export function FilesTab({ id }: { id: string }) {
  const t = useT();
  const errText = useGameErrorText();
  const language = useSettings((s) => s.language);
  const { run } = useProfileActions();
  const [path, setPath] = useState<readonly string[]>([]);
  const at = path.join('/');
  const list = useQuery({ queryKey: ['files', id, at], queryFn: () => listFiles(id, at), staleTime: 0 });
  return (
    <div className="grid grid-cols-1 content-start gap-3 pt-4">
      <div className="flex flex-wrap items-center gap-2">
        <nav aria-label={t('files.path')} className="flex min-w-0 flex-1 flex-wrap items-center gap-1 text-sm">
          {['.minecraft', ...path].map((name, n) => (
            <span key={n} className="flex items-center gap-1">
              {n > 0 && <span className="text-text-muted">/</span>}
              <button type="button" aria-current={n === path.length ? 'location' : undefined} onClick={() => setPath(path.slice(0, n))} className={n === path.length ? 'font-semibold' : 'dbl-link text-text-muted'}>
                {name}
              </button>
            </span>
          ))}
        </nav>
        <button type="button" onClick={() => void run(() => openFolder(id, at))} className="dbl-btn dbl-btn--second dbl-btn--small">
          <Icon name="folder" size={12} />
          {t('instanceSettings.openFolder')}
        </button>
      </div>
      {list.isPending && <Waiting />}
      {list.error != null && <Alert>{errText(list.error)}</Alert>}
      {list.data?.length === 0 && <p className="text-sm text-text-muted">{t('files.empty')}</p>}
      {list.data && list.data.length > 0 && (
        <ul className="dbl-row divide-y divide-border">
          {path.length > 0 && (
            <li>
              <button type="button" onClick={() => setPath(path.slice(0, -1))} className="dbl-group">
                <Icon name="back" size={13} />
                {t('files.up')}
              </button>
            </li>
          )}
          {list.data.map((f) => (
            <li key={f.name}>
              {f.folder ? (
                <button type="button" onClick={() => setPath([...path, f.name])} className="dbl-group">
                  <Icon name="folder" size={13} />
                  <span className="min-w-0 truncate">{f.name}</span>
                </button>
              ) : (
                <p className="dbl-group cursor-default hover:bg-transparent">
                  <Icon name="page" size={13} />
                  <span className="min-w-0 truncate">{f.name}</span>
                  <b>{formatBytes(f.bytes, language)}</b>
                </p>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
