// Der Shop: bisher nur die Bereiche. Hier gibt es nichts zu kaufen, und die Seite lädt und sendet nichts.
// Bevor sich das ändert, müssen die Regeln von Mojang für Verkäufe geprüft sein.
import { Header } from '../components/Header';
import { Icon, type IconName } from '../components/Icon';
import { useT } from '../i18n';

const AREAS = [
  ['cosmetics', 'shirt'],
  ['emotes', 'smile'],
  ['bundles', 'package'],
  ['collections', 'layers'],
  ['premium', 'star'],
  ['partners', 'heart'],
] as const satisfies readonly (readonly [string, IconName])[];

export function Shop() {
  const t = useT();
  return (
    <>
      <Header title={t('nav.shop')} />
      <section aria-label={t('nav.shop')} className="dbl-scroll relative min-h-0 flex-1 overflow-y-auto px-6 py-5">
        <p className="mb-5 max-w-2xl text-sm text-text-muted">{t('shop.text')}</p>
        <ul className="dbl-shop">
          {AREAS.map(([id, icon]) => (
            <li key={id} className="dbl-row">
              <span className="dbl-shop__picture">
                <Icon name={icon} size={26} />
              </span>
              <h2 className="dbl-px text-lg">{t(`shop.${id}`)}</h2>
              <p className="text-xs text-text-muted">{t(`shop.${id}Text`)}</p>
              <span className="dbl-shop__soon">{t('shop.soon')}</span>
            </li>
          ))}
        </ul>
      </section>
    </>
  );
}
