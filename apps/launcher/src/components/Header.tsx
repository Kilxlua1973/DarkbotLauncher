// Kopfzeile jeder Seite: zurück und vor, der Titel, was die Seite dort anbietet, und rechts immer
// dasselbe: laufende Spiele, Bilder, Meldungen, Konto.
import { useQuery } from '@tanstack/react-query';
import { useRef, useState, type ReactNode } from 'react';
import { useT } from '../i18n';
import { INSTANCES_KEY, listInstances, type InstanceView } from '../lib/game';
import { clock } from '../lib/profiles';
import { useGame } from '../stores/game';
import { useNav } from '../stores/navigation';
import { AccountMenu } from './AccountMenu';
import { Icon } from './Icon';
import { NoticeBell } from './Toasts';
import { useDismiss } from './ui';
import { useNow } from './useNow';

interface Props {
  title?: string;
  /** Statt des Titels, z. B. Bild und Name eines Profils. */
  children?: ReactNode;
  /** Knöpfe der Seite. */
  actions?: ReactNode;
}

export function Header({ title, children, actions }: Props) {
  const t = useT();
  const { page, past, future, back, forward, go } = useNav();
  return (
    <header className="dbl-header">
      <div className="-ml-2 flex flex-none">
        <button type="button" disabled={past.length === 0} onClick={back} aria-label={t('nav.back')} title={t('nav.back')} className="dbl-ico">
          <Icon name="back" size={16} />
        </button>
        <button type="button" disabled={future.length === 0} onClick={forward} aria-label={t('nav.forward')} title={t('nav.forward')} className="dbl-ico hidden @[60rem]/main:grid">
          <Icon name="forward" size={16} />
        </button>
      </div>
      {title && <h1 className="dbl-px dbl-px-32 min-w-0 truncate">{title}</h1>}
      {children}
      <div className="ml-auto flex flex-none items-center gap-2">
        {actions}
        <RunningGames />
        <button
          type="button"
          aria-label={t('gallery.title')}
          title={t('gallery.title')}
          aria-current={page === 'gallery' ? 'page' : undefined}
          onClick={() => go('gallery')}
          className="dbl-ico aria-[current]:text-accent"
        >
          <Icon name="camera" size={18} />
        </button>
        <NoticeBell />
        <AccountMenu />
      </div>
    </header>
  );
}

function StopButton({ id, name }: { id: string; name: string }) {
  const t = useT();
  const stop = useGame((s) => s.stop);
  return (
    <button type="button" onClick={() => stop(id)} aria-label={t('running.stopNamed', { name })} className="dbl-btn dbl-btn--second dbl-btn--small">
      <Icon name="stop" size={11} />
      {t('instances.stop')}
    </button>
  );
}

/** Was gerade läuft, mit Zeit und „Beenden“. Ohne Spiel ist hier nichts. */
export function RunningGames() {
  const t = useT();
  const slots = useGame((s) => s.slots);
  const list = useQuery({ queryKey: INSTANCES_KEY, queryFn: listInstances });
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const running = (list.data?.instances ?? []).filter((i) => slots[i.id]?.status === 'running');
  const now = useNow(1, running.length > 0);
  const shown = open && running.length > 1;
  useDismiss(box, shown, () => setOpen(false));
  const time = (i: InstanceView) => {
    const since = i.runningSince ?? slots[i.id]?.since;
    return since ? clock(now - since) : '';
  };
  const [first] = running;
  if (!first) return null;
  return (
    <div ref={box} className="relative">
      <div role="group" aria-label={t('running.title')} className="dbl-box dbl-box--good pr-1 pl-3 text-sm">
        <span className="size-2 bg-success" aria-hidden="true" />
        {running.length === 1 ? (
          <>
            <span className="hidden max-w-44 truncate @[56rem]/main:inline">{first.name}</span>
            <span className="text-text-muted tabular-nums">{time(first)}</span>
            <StopButton id={first.id} name={first.name} />
          </>
        ) : (
          <button type="button" aria-expanded={shown} onClick={() => setOpen(!open)} className="flex h-full cursor-pointer items-center gap-2 pr-2">
            {t('running.many', { n: running.length })}
            <Icon name="down" size={12} />
          </button>
        )}
      </div>
      {shown && (
        <ul className="dbl-popup top-full right-0 mt-1 w-80 p-2 text-sm">
          {running.map((i) => (
            <li key={i.id} className="flex items-center gap-3 px-2 py-1">
              <span className="min-w-0 flex-1 truncate">{i.name}</span>
              <span className="text-text-muted tabular-nums">{time(i)}</span>
              <StopButton id={i.id} name={i.name} />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
