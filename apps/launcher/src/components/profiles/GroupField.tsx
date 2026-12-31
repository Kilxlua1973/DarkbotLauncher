import { useState } from 'react';
import { useT } from '../../i18n';
import { Labelled, Select } from '../ui';

const NEW = '\u0000new';

/** Eigene Gruppe wählen oder gleich eine neue benennen. Leer: keine. */
export function GroupField({ value, onChange, groups }: { value: string; onChange: (group: string) => void; groups: string[] }) {
  const t = useT();
  const [typing, setTyping] = useState(false);
  const known = value && !typing && !groups.includes(value) ? [value, ...groups] : groups;
  return (
    <Labelled label={t('group.one')}>
      {(id) => (
        <span className="grid grid-cols-1 gap-2">
          <Select
            id={id}
            value={typing ? NEW : value}
            onChange={(e) => {
              const isNew = e.target.value === NEW;
              setTyping(isNew);
              onChange(isNew ? '' : e.target.value);
            }}
          >
            <option value="">{t('group.none')}</option>
            {known.map((g) => (
              <option key={g} value={g}>
                {g}
              </option>
            ))}
            <option value={NEW}>{t('group.new')} …</option>
          </Select>
          {typing && <input autoFocus aria-label={t('group.name')} placeholder={t('group.name')} maxLength={32} value={value} onChange={(e) => onChange(e.target.value)} className="dbl-input" />}
        </span>
      )}
    </Labelled>
  );
}
