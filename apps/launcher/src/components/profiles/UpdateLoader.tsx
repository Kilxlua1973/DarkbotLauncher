// Knopf „Fabric Loader aktualisieren“: stellt die neueste fertige Version ein, wenn sie neuer ist als die
// im Profil. Er steht nach einem Absturz im Protokoll und im Reiter „Mods“.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useT } from '../../i18n';
import { INSTANCES_KEY } from '../../lib/game';
import { getInstance, updateInstance } from '../../lib/instance';
import { defaultLoaderVersion, listLoaderVersions } from '../../lib/versions';
import { useGame } from '../../stores/game';
import { notify } from '../../stores/notices';
import { useGameErrorText } from '../gameText';

const numbers = (v: string) => (v.split(/[-+]/)[0] ?? '').split('.').map((n) => Number(n) || 0);
function isOlder(a: string, b: string): boolean {
  const [x, y] = [numbers(a), numbers(b)];
  const i = y.findIndex((n, at) => n !== (x[at] ?? 0));
  return i !== -1 && (x[i] ?? 0) < (y[i] ?? 0);
}

/** Die neue Version, oder null: Es gibt keine neuere, sie reicht den Mods nicht, oder das Profil hat
 * inzwischen einen anderen Loader. Dann ändert sich nichts. */
async function updateFabric(id: string, needs: string): Promise<string | null> {
  const { game } = await getInstance(id);
  if (game.loader.kind !== 'fabric') return null;
  const list = await listLoaderVersions('fabric', game.minecraft);
  const version = defaultLoaderVersion(list);
  // Die Liste beginnt mit der neuesten. Was nicht darin steht, ist älter als alles, was es noch gibt.
  const at = (v: string | null | undefined) => list.findIndex((l) => l.version === v);
  const now = at(game.loader.version);
  if (version === '' || isOlder(version, needs) || (now !== -1 && now <= at(version))) return null;
  await updateInstance(id, { game: { minecraft: game.minecraft, loader: { kind: 'fabric', version } } });
  return version;
}

/** `needs`: Mindestens diese Version muss es sein. */
export function UpdateLoader({ id, needs }: { id: string; needs: string }) {
  const t = useT();
  const qc = useQueryClient();
  const errText = useGameErrorText();
  const busy = useGame((s) => (s.slots[id]?.status ?? 'idle') !== 'idle');
  const update = useMutation({
    mutationFn: () => updateFabric(id, needs),
    onSuccess: async (version) => {
      if (version === null) return notify(t('loader.noNewer'), { bad: true });
      notify(t('loader.updated', { version }));
      await Promise.all([INSTANCES_KEY, ['instance', id], ['content', id]].map((queryKey) => qc.invalidateQueries({ queryKey })));
    },
    onError: (e) => notify(errText(e), { bad: true }),
  });
  return (
    <button type="button" disabled={busy || update.isPending} onClick={() => update.mutate()} className="dbl-link">
      {t('loader.update')}
    </button>
  );
}
