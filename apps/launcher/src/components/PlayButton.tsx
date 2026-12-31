// Großer „Spielen“-Knopf mit Profilauswahl. Ohne Profil spielt er die neueste Version.
import { useId } from 'react';
import { useT } from '../i18n';
import type { InstanceView } from '../lib/game';
import { Icon } from './Icon';
import { Picture } from './Picture';
import { loaderText } from './profiles/ProfileRow';

interface Props {
  profiles: InstanceView[];
  selected: InstanceView | null;
  onSelect: (id: string) => void;
  onPlay: () => void;
  /** „Spielen“, oder was der Launcher gerade dafür tut. */
  label: string;
  disabled: boolean;
}

export function PlayButton({ profiles, selected, onSelect, onPlay, label, disabled }: Props) {
  const t = useT();
  const selectId = useId();
  return (
    <div className="dbl-start">
      <div className="dbl-start__pick">
        {selected ? <Picture profile={selected} size={44} /> : <Icon name="cube" size={30} />}
        <span className="min-w-0 flex-1" aria-hidden="true">
          <span className="block truncate font-semibold">{selected?.name ?? t('home.newest')}</span>
          {selected && (
            <span className="block truncate text-xs text-text-muted">
              {selected.minecraft} · {loaderText(selected)}
            </span>
          )}
        </span>
        {profiles.length > 0 && <Icon name="down" size={14} className="text-text-muted" />}
        <label htmlFor={selectId} className="sr-only">
          {t('home.selectInstance')}
        </label>
        {/* Liegt durchsichtig über dem Kasten: So ist es überall eine ganz normale Auswahl. */}
        <select id={selectId} value={selected?.id ?? ''} disabled={profiles.length === 0} onChange={(e) => onSelect(e.target.value)}>
          {profiles.length === 0 && <option value="">{t('home.newest')}</option>}
          {profiles.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name} · {p.minecraft}
            </option>
          ))}
        </select>
      </div>
      <button type="button" disabled={disabled} onClick={onPlay} className="dbl-btn dbl-btn--glow dbl-start__button">
        <Icon name="play" size={18} />
        {label}
      </button>
    </div>
  );
}
