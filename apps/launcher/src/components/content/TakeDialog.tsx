// Mods, Einstellungen, Welten … aus einem anderen eigenen Profil dazukopieren. Vorhandenes bleibt.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { useT } from '../../i18n';
import { TAKE_PARTS, takeContent, type TakePart } from '../../lib/content';
import type { InstanceView } from '../../lib/game';
import { formatBytes } from '../../lib/profiles';
import { notify } from '../../stores/notices';
import { useSettings } from '../../stores/settings';
import { useGameErrorText } from '../gameText';
import { useProfiles } from '../profiles/useProfiles';
import { Alert, Dialog, Labelled, Select, Waiting } from '../ui';

export function TakeDialog({ profile, onClose }: { profile: InstanceView; onClose: () => void }) {
  const t = useT();
  const qc = useQueryClient();
  const errText = useGameErrorText();
  const language = useSettings((s) => s.language);
  const others = (useProfiles().data?.instances ?? []).filter((p) => p.id !== profile.id);
  // Am ehesten passt eines mit derselben Version und demselben Loader.
  const fits = (p: InstanceView) => Number(p.minecraft === profile.minecraft) + Number(p.loader === profile.loader);
  const best = others.reduce<InstanceView | null>((a, b) => (a && fits(a) >= fits(b) ? a : b), null);
  const [chosen, setChosen] = useState('');
  const from = others.find((p) => p.id === chosen) ?? best;
  const [parts, setParts] = useState<readonly TakePart[]>(['mods', 'config']);
  const take = useMutation({
    mutationFn: () => takeContent(profile.id, from?.id ?? '', [...parts]),
    onSuccess: ({ files, kept, bytes }) => {
      notify([t('take.done', { files, size: formatBytes(bytes, language) }), ...(kept > 0 ? [t('take.kept', { n: kept })] : [])].join(' '));
      for (const key of ['content', 'worlds']) void qc.invalidateQueries({ queryKey: [key, profile.id] });
      onClose();
    },
  });
  const otherGame = from && parts.includes('mods') && (from.minecraft !== profile.minecraft || from.loader !== profile.loader);
  return (
    <Dialog title={t('take.title')} onClose={onClose} busy={take.isPending} width={480}>
      {!from ? (
        <p className="text-sm text-text-muted">{t('take.none')}</p>
      ) : (
        <form
          className="grid grid-cols-1 gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (parts.length > 0) take.mutate();
          }}
        >
          <Labelled label={t('take.from')}>
            {(id) => (
              <Select id={id} value={from.id} onChange={(e) => setChosen(e.target.value)}>
                {others.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.minecraft})
                  </option>
                ))}
              </Select>
            )}
          </Labelled>
          <fieldset className="grid grid-cols-1 gap-1">
            <legend className="mb-2 text-sm font-semibold">{t('take.what')}</legend>
            {TAKE_PARTS.map((part) => (
              <label key={part} className="flex cursor-pointer items-center gap-3 py-0.5">
                <input type="checkbox" checked={parts.includes(part)} onChange={(e) => setParts(e.target.checked ? [...parts, part] : parts.filter((p) => p !== part))} />
                {t(`take.part.${part}`)}
              </label>
            ))}
          </fieldset>
          <p className="text-xs text-text-muted">{t('take.hint')}</p>
          {otherGame && <p className="text-sm text-warning">{t('take.otherGame')}</p>}
          {take.isPending && <Waiting>{t('instanceSettings.copying')}</Waiting>}
          {take.error != null && <Alert>{errText(take.error)}</Alert>}
          <div className="dbl-foot">
            <button type="button" disabled={take.isPending} onClick={onClose} className="dbl-btn dbl-btn--second">
              {t('versions.cancel')}
            </button>
            <button type="submit" disabled={take.isPending || parts.length === 0} className="dbl-btn">
              {t('take.go')}
            </button>
          </div>
        </form>
      )}
    </Dialog>
  );
}
