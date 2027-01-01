// Bausteine der Oberfläche: Fenster, Auswahl, Schalter, Menü, Reiter. Das Aussehen steht in design.css.
import { useEffect, useId, useRef, useState, type ComponentProps, type ReactNode, type RefObject } from 'react';
import { useT } from '../i18n';
import { Icon, type IconName } from './Icon';

interface DialogProps {
  title: ReactNode;
  onClose: () => void;
  children: ReactNode;
  /** In Punkten bei normaler Schriftgröße. */
  width?: number;
  /** Gerade wird etwas getan, das man nicht mittendrin verlässt. */
  busy?: boolean;
  /** Hier wird etwas eingegeben: Ein Klick daneben soll es nicht verwerfen. */
  sticky?: boolean;
}

/** Ein Fenster über der Seite. Der Browser hält den Fokus darin und schließt es mit Escape. */
export function Dialog({ title, onClose, children, width, busy = false, sticky = false }: DialogProps) {
  const t = useT();
  const titleId = useId();
  const box = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const dialog = box.current;
    if (dialog && !dialog.open) {
      dialog.showModal();
      // Von sich aus nähme der Browser das Kreuz. `autoFocus` wirkt erst, wenn das Fenster schon offen ist.
      (dialog.querySelector<HTMLElement>('[data-focus]') ?? dialog).focus();
    }
    return () => dialog?.close();
  }, []);
  // Nur ein Klick, der auch daneben begonnen hat: Wer Text markiert und dabei hinausrutscht, meint das nicht.
  const outside = useRef(false);
  return (
    <dialog
      ref={box}
      aria-labelledby={titleId}
      tabIndex={-1}
      className="dbl-dialog"
      style={width ? ({ '--breite': width } as React.CSSProperties) : undefined}
      onCancel={(e) => {
        // Auch die Dateiauswahl in einem Formular meldet „cancel“.
        if (e.target !== e.currentTarget) return;
        e.preventDefault();
        if (!busy) onClose();
      }}
      onPointerDown={(e) => {
        outside.current = e.target === e.currentTarget;
      }}
      onClick={(e) => {
        if (e.target === e.currentTarget && outside.current && !busy && !sticky) onClose();
      }}
    >
      <div className="dbl-dialog__head">
        <h2 id={titleId} className="dbl-px min-w-0 flex-1 truncate">
          {title}
        </h2>
        <button type="button" aria-label={t('ui.close')} title={t('ui.close')} disabled={busy} onClick={onClose} className="dbl-ico">
          <Icon name="close" size={12} />
        </button>
      </div>
      <div className="dbl-dialog__body dbl-scroll">{children}</div>
    </dialog>
  );
}

/** Schließt etwas Aufgeklapptes: Klick daneben oder Escape. */
export function useDismiss(box: RefObject<HTMLElement | null>, open: boolean, onClose: () => void) {
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) close.current();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      e.stopPropagation();
      close.current();
    };
    document.addEventListener('pointerdown', onDown, true);
    document.addEventListener('keydown', onKey, true);
    return () => {
      document.removeEventListener('pointerdown', onDown, true);
      document.removeEventListener('keydown', onKey, true);
    };
  }, [box, open]);
}

export interface MenuItem {
  icon: IconName;
  label: string;
  run: () => void;
  bad?: boolean;
  disabled?: boolean;
}

/** Knopf mit einer Liste von Befehlen darunter: drei Punkte, oder mit Symbol und Text. */
export function Menu({ label, items, small = false, icon }: { label: string; items: MenuItem[]; small?: boolean; icon?: IconName }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const close = () => {
    setOpen(false);
    button.current?.focus();
  };
  useDismiss(box, open, close);
  useEffect(() => {
    if (open) list.current?.querySelector<HTMLElement>('[role=menuitem]:not(:disabled)')?.focus();
  }, [open]);
  const onKeyDown = (e: React.KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const all = [...(list.current?.querySelectorAll<HTMLElement>('[role=menuitem]:not(:disabled)') ?? [])];
    all[(all.indexOf(document.activeElement as HTMLElement) + step + all.length) % all.length]?.focus();
  };
  return (
    <div ref={box} className="relative flex-none">
      <button
        ref={button}
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={label}
        title={icon ? undefined : label}
        onClick={() => setOpen(!open)}
        className={`dbl-btn dbl-btn--second ${icon ? '' : 'dbl-btn--icon'} ${small ? 'dbl-btn--small' : ''}`}
      >
        <Icon name={icon ?? 'dots'} size={icon ? 13 : 14} />
        {icon && (
          <>
            {label}
            <Icon name="down" size={10} />
          </>
        )}
      </button>
      {open && (
        <div ref={list} role="menu" aria-label={label} onKeyDown={onKeyDown} className="dbl-popup dbl-menu top-full right-0 mt-1">
          {items.map((item) => (
            <button
              key={item.label}
              type="button"
              role="menuitem"
              tabIndex={-1}
              disabled={item.disabled}
              onClick={() => {
                close();
                item.run();
              }}
              className={item.bad ? 'dbl-bad' : ''}
            >
              <Icon name={item.icon} size={13} />
              {item.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

interface TabsProps<T extends string> {
  /** Davon heißen die Reiter `<id>-<Reiter>` und der Inhalt `<id>-panel`. */
  id: string;
  label: string;
  value: T;
  options: { id: T; label: string; count?: number }[];
  onChange: (id: T) => void;
}

/** Reiter; mit den Pfeiltasten geht es zum nächsten. Den Inhalt zeichnet die Seite. */
export function Tabs<T extends string>({ id, label, value, options, onChange }: TabsProps<T>) {
  const onKeyDown = (e: React.KeyboardEvent) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const next = options[(options.findIndex((o) => o.id === value) + step + options.length) % options.length];
    if (!next) return;
    onChange(next.id);
    document.getElementById(`${id}-${next.id}`)?.focus();
  };
  return (
    <div role="tablist" aria-label={label} onKeyDown={onKeyDown} className="dbl-tabs">
      {options.map((o) => (
        <button key={o.id} id={`${id}-${o.id}`} type="button" role="tab" aria-selected={o.id === value} aria-controls={`${id}-panel`} tabIndex={o.id === value ? 0 : -1} onClick={() => onChange(o.id)} className="dbl-px">
          {o.label}
          {o.count !== undefined && o.count > 0 && <small>{o.count}</small>}
        </button>
      ))}
    </div>
  );
}

export function Select({ className = '', children, ...props }: ComponentProps<'select'>) {
  return (
    <span className={`dbl-select ${className}`}>
      <select {...props} className="dbl-input">
        {children}
      </select>
      <Icon name="down" size={12} />
    </span>
  );
}

/** Kleine Auswahl in einer Leiste: „Version: Alle“. `short`: Die Auswahl sagt schon selbst, worum es geht. */
export function Pick({ label, short = false, children, ...props }: ComponentProps<'select'> & { label: string; short?: boolean }) {
  const id = useId();
  return (
    <span className="dbl-pick">
      <span className={short ? 'sr-only' : ''}>
        <label htmlFor={id}>{label}</label>:
      </span>
      <select {...props} id={id}>
        {children}
      </select>
      <Icon name="down" size={10} />
    </span>
  );
}

export function SearchField({ label, value, onChange, className = '' }: { label: string; value: string; onChange: (v: string) => void; className?: string }) {
  const t = useT();
  return (
    <div role="search" className={`dbl-field ${className}`}>
      <Icon name="search" size={14} />
      <input
        type="text"
        aria-label={label}
        placeholder={label}
        value={value}
        spellCheck={false}
        autoComplete="off"
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key !== 'Escape' || !value) return;
          e.stopPropagation();
          onChange('');
        }}
      />
      {value && (
        <button type="button" aria-label={t('ui.clearSearch')} title={t('ui.clearSearch')} onClick={() => onChange('')} className="dbl-ico -mr-2">
          <Icon name="close" size={10} />
        </button>
      )}
    </div>
  );
}

export function Switch({ id, label, checked, onChange, disabled }: { id?: string; label: string; checked: boolean; onChange: (on: boolean) => void; disabled?: boolean }) {
  return (
    <input
      id={id}
      type="checkbox"
      role="switch"
      aria-label={label}
      checked={checked}
      disabled={disabled}
      onChange={(e) => onChange(e.target.checked)}
      className="dbl-switch disabled:cursor-not-allowed disabled:opacity-50"
    />
  );
}

/** Wenige Möglichkeiten nebeneinander, eine davon gilt. */
export function Choice<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: { id: T; label: string }[]; onChange: (id: T) => void }) {
  const name = useId();
  return (
    <div role="radiogroup" aria-label={label} className="dbl-choice">
      {options.map((o) => (
        <label key={o.id} className="dbl-px">
          <input type="radio" name={name} value={o.id} checked={value === o.id} onChange={() => onChange(o.id)} className="sr-only" />
          {o.label}
        </label>
      ))}
    </div>
  );
}

/** Beschriftung über einem Feld. */
export function Labelled({ label, hint, children }: { label: string; hint?: ReactNode; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="dbl-label">
      <label htmlFor={id}>{label}</label>
      {children(id)}
      {hint && <p className="text-xs font-normal text-text-muted">{hint}</p>}
    </div>
  );
}

export function Waiting({ children }: { children?: ReactNode }) {
  const t = useT();
  return (
    <p role="status" className="flex items-center gap-2 text-sm text-text-muted">
      <span className="dbl-spinner inline-block size-2 bg-accent" aria-hidden="true" />
      {children ?? t('ui.loading')}
    </p>
  );
}

export function Alert({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="text-sm text-danger">
      {children}
    </p>
  );
}
