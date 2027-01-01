// Eine bestimmte Fassung wählen. Zuerst die, die zum Profil passen; auf Wunsch alle.
import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useT, type MessageKey } from '../../i18n';
import { projectVersions, searchLoaders, type ProjectKind } from '../../lib/content';
import type { InstanceView } from '../../lib/game';
import { formatBytes } from '../../lib/profiles';
import { useSettings } from '../../stores/settings';
import { useGameErrorText } from '../gameText';
import { Alert, Dialog, Waiting } from '../ui';

interface Props {
  project: string;
  title: string;
  kind: ProjectKind;
  /** Ohne Profil (Modpack): alle Fassungen. */
  profile: InstanceView | null;
  /** Diese ist gerade eingebaut. */
  current?: string | null;
  onPick: (version: string) => void;
  onClose: () => void;
}

const SHOWN = 60;

export function VersionDialog({ project, title, kind, profile, current, onPick, onClose }: Props) {
  const t = useT();
  const errText = useGameErrorText();
  const language = useSettings((s) => s.language);
  const [all, setAll] = useState(false);
  const loaders = profile ? searchLoaders(kind, profile.loader) : [];
  const minecraft = profile && !all ? [profile.minecraft] : [];
  const versions = useQuery({ queryKey: ['mods-versions', project, loaders, minecraft], queryFn: () => projectVersions(project, loaders, minecraft), staleTime: 5 * 60 * 1000 });
  const list = versions.data ?? [];
  return (
    <Dialog title={t('content.versionsOf', { name: title })} onClose={onClose} width={620}>
      {profile && (
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" checked={all} onChange={(e) => setAll(e.target.checked)} />
          {t('content.versionsAll', { version: profile.minecraft })}
        </label>
      )}
      {profile && <p className="text-sm text-text-muted">{t('content.versionsInto', { name: profile.name })}</p>}
      {versions.isPending && <Waiting />}
      {versions.error != null && <Alert>{errText(versions.error)}</Alert>}
      {versions.data && list.length === 0 && <p className="text-sm text-text-muted">{t('content.versionsNone')}</p>}
      <ul className="grid grid-cols-1 gap-1">
        {list.slice(0, SHOWN).map((v) => (
          <li key={v.id} className="dbl-row flex items-center gap-3 px-3 py-2 text-sm">
            <div className="min-w-0 flex-1">
              <p className="truncate font-semibold">
                {v.number}
                {v.kind !== 'release' && <span className="ml-2 text-xs font-normal text-warning">{t(`content.kind.${v.kind}` as MessageKey)}</span>}
              </p>
              <p className="truncate text-xs text-text-muted">
                {[new Date(v.published).toLocaleDateString(language, { dateStyle: 'medium' }), formatBytes(v.size, language), shorten(v.minecraft)].join(' · ')}
              </p>
            </div>
            {v.id === current ? (
              <span className="text-xs text-success">{t('content.there')}</span>
            ) : (
              <button type="button" onClick={() => onPick(v.id)} className="dbl-btn dbl-btn--second dbl-btn--small">
                {t('content.take')}
              </button>
            )}
          </li>
        ))}
      </ul>
      {list.length > SHOWN && <p className="text-xs text-text-muted">{t('content.versionsMore', { n: SHOWN })}</p>}
    </Dialog>
  );
}

const shorten = (minecraft: string[]) => (minecraft.length > 4 ? `${minecraft.slice(-3).reverse().join(', ')} …` : [...minecraft].reverse().join(', '));
