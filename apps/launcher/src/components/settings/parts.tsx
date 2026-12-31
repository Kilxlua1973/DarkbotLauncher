// Bausteine der Einstellungsseite: Abschnitt mit Überschrift, Zeile, Schalter, Auswahl.
import { useId, type ComponentProps, type ReactNode } from 'react';
import { useT } from '../../i18n';
import { isTauri } from '../../lib/tauri';
import { sectionElementId, SECTIONS, type SectionId } from './sections';
import { SettingsIcon } from './SettingsIcon';

export function Section({ id, children }: { id: SectionId; children: ReactNode }) {
  const t = useT();
  const { icon, title, hint } = SECTIONS[id];
  const titleId = `${sectionElementId(id)}-title`;
  return (
    <section id={sectionElementId(id)} aria-labelledby={titleId} className="flex scroll-mt-6 flex-col">
      {/* Der Sprung aus der Liste links setzt den Fokus hierher, damit die Tastatur dort weitermacht. */}
      <h2 id={titleId} tabIndex={-1} className="font-pixel flex items-center gap-3 border-b border-border pb-3 text-base text-accent uppercase outline-none">
        <SettingsIcon name={icon} />
        <span className="min-w-0">{t(title)}</span>
      </h2>
      <p className="mt-3 text-sm text-text-muted">{t(hint)}</p>
      {children}
    </section>
  );
}

/** Links steht, was es ist, rechts das Bedienelement. Bei wenig Platz rutscht es darunter. */
export function Row({ label, hint, hintId, htmlFor, children }: { label: string; hint?: ReactNode; hintId?: string; htmlFor?: string; children?: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3 border-b border-border py-4 last:border-b-0">
      <div className="min-w-0 flex-[1_1_14rem]">
        {htmlFor ? (
          <label htmlFor={htmlFor} className="cursor-pointer text-base text-text">
            {label}
          </label>
        ) : (
          <span className="text-base text-text">{label}</span>
        )}
        {hint && (
          <p id={hintId} className="mt-1 text-sm text-text-muted">
            {hint}
          </p>
        )}
      </div>
      {children}
    </div>
  );
}

export function SwitchRow({ label, hint, checked, onChange }: { label: string; hint: string; checked: boolean; onChange: (on: boolean) => void }) {
  const id = useId();
  return (
    <Row label={label} hint={hint} hintId={`${id}-hint`} htmlFor={id}>
      <input
        id={id}
        type="checkbox"
        role="switch"
        checked={checked}
        aria-describedby={`${id}-hint`}
        onChange={(e) => onChange(e.target.checked)}
        className="dbl-switch"
      />
    </Row>
  );
}

export function Select({ icon, className = '', children, ...props }: ComponentProps<'select'> & { icon?: ReactNode }) {
  return (
    <span className="relative inline-flex max-w-full items-center">
      {icon && <span className="pointer-events-none absolute left-3">{icon}</span>}
      <select
        {...props}
        className={`font-pixel min-h-11 w-full min-w-56 cursor-pointer appearance-none truncate border border-b-2 border-accent bg-panel-active py-2 pr-11 text-sm text-text uppercase ${icon ? 'pl-13' : 'pl-4'} ${className}`}
      >
        {children}
      </select>
      <SettingsIcon name="down" size={18} className="pointer-events-none absolute right-3 text-text" />
    </span>
  );
}

export function PanelButton({ icon, children, className = '', ...props }: ComponentProps<'button'> & { icon?: ReactNode }) {
  return (
    <button
      type="button"
      {...props}
      className={`font-pixel flex min-h-11 items-center justify-center gap-2 border border-b-2 border-accent bg-panel-active px-4 py-2 text-sm text-text uppercase hover:brightness-125 disabled:cursor-not-allowed disabled:opacity-50 ${className}`}
    >
      {icon}
      {children}
    </button>
  );
}

/** Im Browser (Vorschau beim Entwickeln) gibt es keine settings.json und keine Ordner. */
export function DesktopOnly({ children }: { children: ReactNode }) {
  const t = useT();
  return isTauri() ? children : <p className="py-4 text-sm text-text-muted">{t('settings.desktopOnly')}</p>;
}
