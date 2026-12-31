// Etwas in ein Profil einbauen: laden mit Fortschritt, danach sagen, was dazukam und was fehlt.
import { useQueryClient } from '@tanstack/react-query';
import { useT } from '../../i18n';
import { addMissing, installContent, type Installed, type Place } from '../../lib/content';
import { useDownloads } from '../../stores/downloads';
import { notify } from '../../stores/notices';

const FIRST = 6;
const names = (list: string[]) => list.slice(0, FIRST).join(', ') + (list.length > FIRST ? ` +${list.length - FIRST}` : '');

export function useInstall() {
  const t = useT();
  const qc = useQueryClient();
  const refresh = (id: string) =>
    Promise.all([qc.invalidateQueries({ queryKey: ['content', id] }), qc.invalidateQueries({ queryKey: ['content-updates', id] }), qc.invalidateQueries({ queryKey: ['worlds', id] })]);

  const run = async (place: Place, label: string, load: () => Promise<Installed>): Promise<boolean> => {
    const done = await useDownloads.getState().work(label, load, place.id);
    await refresh(place.id);
    if (!done) return false;
    if (done.added.length > 0) notify(t('content.added', { names: names(done.added) }));
    else if (done.missing.length === 0) notify(t('content.nothingNew'));
    if (done.missing.length > 0) notify(t('content.noVersionFor', { names: names(done.missing) }), { bad: true });
    for (const [a, b] of done.conflicts) notify(t('content.conflict', { a, b }), { bad: true });
    return true;
  };
  return {
    refresh,
    /** `version` weglassen: die neueste fertige, die zum Profil passt. */
    install: (place: Place, label: string, wanted: { project: string; version?: string }[], optional = false) => run(place, label, () => installContent(place, wanted, optional)),
    addMissing: (place: Place) => run(place, t('content.missingLabel'), () => addMissing(place.id)),
  };
}
