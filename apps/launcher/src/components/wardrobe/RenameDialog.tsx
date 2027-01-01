import { useState } from 'react';
import { useT } from '../../i18n';
import { Dialog, Labelled } from '../ui';

export function RenameDialog({ name, onSave, onClose }: { name: string; onSave: (name: string) => void; onClose: () => void }) {
  const t = useT();
  const [typed, setTyped] = useState(name);
  return (
    <Dialog title={t('skins.rename')} onClose={onClose} width={420} sticky>
      <form
        className="grid grid-cols-1 gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          onClose();
          onSave(typed);
        }}
      >
        <Labelled label={t('instances.name')}>{(id) => <input id={id} data-focus required maxLength={40} value={typed} onChange={(e) => setTyped(e.target.value)} className="dbl-input" />}</Labelled>
        <div className="dbl-foot">
          <button type="button" onClick={onClose} className="dbl-btn dbl-btn--second">
            {t('versions.cancel')}
          </button>
          <button type="submit" disabled={!typed.trim()} className="dbl-btn">
            {t('instanceSettings.save')}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
