// Alle Bilder aus dem Spiel, über alle Profile.
import { useQuery } from '@tanstack/react-query';
import { ShotGrid } from '../components/content/Shots';
import { useGameErrorText } from '../components/gameText';
import { Header } from '../components/Header';
import { Alert, Waiting } from '../components/ui';
import { useT } from '../i18n';
import { allShots, shotsKey } from '../lib/content';
import { isTauri } from '../lib/tauri';

export function Gallery() {
  const t = useT();
  const errText = useGameErrorText();
  const shots = useQuery({ queryKey: shotsKey(null), queryFn: allShots, enabled: isTauri() });
  return (
    <>
      <Header title={t('gallery.title')} />
      <section aria-label={t('gallery.title')} className="dbl-scroll relative min-h-0 flex-1 overflow-y-auto px-6 py-5">
        {!isTauri() ? (
          <p className="text-text-muted">{t('settings.desktopOnly')}</p>
        ) : shots.isPending ? (
          <Waiting />
        ) : shots.error ? (
          <Alert>{errText(shots.error)}</Alert>
        ) : shots.data.length === 0 ? (
          <p className="text-text-muted">{t('shot.none')}</p>
        ) : (
          <ShotGrid shots={shots.data} />
        )}
      </section>
    </>
  );
}
