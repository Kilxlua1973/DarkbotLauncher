// Navigation: oben das Logo, darunter die Seiten.
import logo from '../assets/logo-96.webp';
import { useT, type MessageKey } from '../i18n';
import { areaOf, PAGES, useNav } from '../stores/navigation';
import { useSettings } from '../stores/settings';
import { Icon, type IconName } from './Icon';

const ICONS: Record<(typeof PAGES)[number], IconName> = {
  home: 'home',
  instances: 'grid',
  mods: 'mods',
  skins: 'head',
  capes: 'cape',
  shop: 'shop',
  darkbot: 'robot',
  settings: 'gear',
};

export function Sidebar() {
  const t = useT();
  const area = areaOf(useNav((s) => s.page));
  const go = useNav((s) => s.go);
  const labels = useSettings((s) => s.appearance.sidebarLabels);

  return (
    <nav aria-label={t('nav.main')} className="dbl-sidebar flex shrink-0 gap-1 border-border bg-panel">
      <div className="dbl-brand">
        <img src={logo} alt="" />
        <span className="dbl-px">
          Dark<span className="text-accent">Bot</span>
          <span className="block text-text-muted">Launcher</span>
        </span>
      </div>
      <ul className="dbl-sidebar__list flex gap-1">
        {PAGES.map((p) => (
          <li key={p}>
            <button
              type="button"
              onClick={() => go(p)}
              aria-current={area === p ? 'page' : undefined}
              aria-label={t(`nav.${p}` as MessageKey)}
              title={labels ? undefined : t(`nav.${p}` as MessageKey)}
              className="dbl-nav-item dbl-px"
            >
              <Icon name={ICONS[p]} size={16} />
              <span className="dbl-nav-item__label">{t(`nav.${p}` as MessageKey)}</span>
            </button>
          </li>
        ))}
      </ul>
    </nav>
  );
}
