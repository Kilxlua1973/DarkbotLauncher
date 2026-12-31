// Navigation: oben das Logo, darunter die Seiten, unten das Konto.
import { useT, type MessageKey } from '../i18n';
import { PAGES, useNav } from '../stores/navigation';
import { AccountMenu } from './AccountMenu';
import { Logo } from './Logo';
import { PixelIcon } from './PixelIcon';

export function Sidebar() {
  const t = useT();
  const page = useNav((s) => s.page);
  const go = useNav((s) => s.go);

  return (
    <nav aria-label={t('nav.main')} className="dbl-sidebar flex shrink-0 gap-1 border-border bg-surface p-3">
      <div className="dbl-sidebar__brand flex items-center gap-2 px-2 py-2">
        <Logo size={32} />
        <span className="font-pixel text-sm leading-tight text-text">
          DARKBOT
          <br />
          <span className="text-accent">LAUNCHER</span>
        </span>
      </div>
      <ul className="dbl-sidebar__list flex gap-1">
        {PAGES.map((p) => (
          <li key={p}>
            <button
              type="button"
              onClick={() => go(p)}
              aria-current={page === p ? 'page' : undefined}
              className={`dbl-nav-item flex w-full items-center gap-3 rounded-dbl px-3 py-2 text-left transition-colors ${
                page === p ? 'bg-primary text-primary-text' : 'text-text-muted hover:bg-surface-hover hover:text-text'
              }`}
            >
              <PixelIcon name={p} />
              <span className="dbl-nav-item__label">{t(`nav.${p}` as MessageKey)}</span>
            </button>
          </li>
        ))}
      </ul>
      <AccountMenu />
    </nav>
  );
}
