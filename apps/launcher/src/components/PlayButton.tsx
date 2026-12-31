// Großer „Spielen“-Knopf mit Instanzauswahl. Ohne Instanz ist er deaktiviert und erklärt warum.
import { useId } from 'react';
import { useT } from '../i18n';

export interface InstanceOption {
  id: string;
  name: string;
  version: string;
}

interface Props {
  instances: InstanceOption[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onPlay: (id: string) => void;
}

export function PlayButton({ instances, selectedId, onSelect, onPlay }: Props) {
  const t = useT();
  const selectId = useId();
  const selected = instances.find((i) => i.id === selectedId) ?? instances[0] ?? null;

  return (
    // shrink-0: Was überstehende Ecken abschneidet, drückt eine volle Seite sonst auf Strichhöhe zusammen.
    <div className="dbl-play inline-flex shrink-0 items-stretch overflow-hidden rounded-dbl border border-border bg-surface shadow-lg">
      <button
        type="button"
        disabled={!selected}
        onClick={() => selected && onPlay(selected.id)}
        className="dbl-play__button font-pixel bg-primary px-10 py-4 text-2xl text-primary-text transition-colors hover:bg-primary-hover disabled:cursor-not-allowed disabled:opacity-50"
      >
        {t('home.play')}
      </button>
      <label htmlFor={selectId} className="sr-only">
        {t('home.selectInstance')}
      </label>
      <select
        id={selectId}
        value={selected?.id ?? ''}
        disabled={instances.length === 0}
        onChange={(e) => onSelect(e.target.value)}
        className="min-w-56 bg-surface px-4 text-text outline-none disabled:opacity-60"
      >
        {instances.length === 0 && <option value="">{t('home.noInstance')}</option>}
        {instances.map((i) => (
          <option key={i.id} value={i.id}>
            {i.name} · {i.version}
          </option>
        ))}
      </select>
    </div>
  );
}
