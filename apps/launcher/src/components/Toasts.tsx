// Kurze Meldungen unten im Fenster und die Glocke in der Kopfzeile, unter der die letzten stehen bleiben.
import { useEffect, useRef, useState } from 'react';
import { useT } from '../i18n';
import { notify, useNotices, type Notice } from '../stores/notices';
import { useGameErrorText } from './gameText';
import { Icon } from './Icon';
import { useDismiss } from './ui';
import { useWhen } from './useWhen';

/** Solange bleibt eine Meldung stehen; mit „Rückgängig“ länger. */
const SHORT = 5000;
const LONG = 12000;

function useUndo() {
  const t = useT();
  const errText = useGameErrorText();
  return async (notice: Notice) => {
    useNotices.getState().used(notice.id);
    try {
      await notice.undo?.();
      notify(t('notice.undone'));
    } catch (e) {
      notify(errText(e), { bad: true });
    }
  };
}

function NoticeIcon({ notice, size }: { notice: Notice; size: number }) {
  if (notice.busy) return <span className="dbl-spinner inline-block size-3 flex-none bg-accent" aria-hidden="true" />;
  return <Icon name={notice.bad ? 'warn' : 'check'} size={size} className={notice.bad ? 'text-danger' : 'text-success'} />;
}

function Toast({ notice }: { notice: Notice }) {
  const t = useT();
  const undo = useUndo();
  const hide = useNotices((s) => s.hide);
  const [held, setHeld] = useState(false);
  useEffect(() => {
    if (held || notice.busy) return;
    const timer = setTimeout(() => hide(notice.id), notice.undo || notice.bad ? LONG : SHORT);
    return () => clearTimeout(timer);
  }, [held, hide, notice]);
  return (
    // Wer gerade darauf zeigt oder liest, dem läuft sie nicht weg.
    <div className="dbl-toast" onPointerEnter={() => setHeld(true)} onPointerLeave={() => setHeld(false)} onFocus={() => setHeld(true)} onBlur={() => setHeld(false)}>
      <NoticeIcon notice={notice} size={16} />
      <p className="min-w-0 flex-1 break-words">{notice.text}</p>
      {notice.undo && (
        <button type="button" onClick={() => void undo(notice)} className="dbl-btn dbl-btn--small">
          {t('notice.undo')}
        </button>
      )}
      <button type="button" aria-label={t('ui.close')} onClick={() => hide(notice.id)} className="dbl-ico">
        <Icon name="close" size={10} />
      </button>
    </div>
  );
}

export function Toasts() {
  const { list, shown } = useNotices();
  return (
    <div className="dbl-toasts" role="status" aria-live="polite">
      {list
        .filter((n) => shown.includes(n.id))
        .reverse()
        .map((n) => (
          <Toast key={n.id} notice={n} />
        ))}
    </div>
  );
}

export function NoticeBell() {
  const t = useT();
  const when = useWhen();
  const undo = useUndo();
  const { list, unread, read, clear } = useNotices();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useDismiss(box, open, () => setOpen(false));
  const label = unread > 0 ? t('notice.unread', { n: unread }) : t('notice.title');
  return (
    <div ref={box} className="relative flex-none">
      <button
        type="button"
        aria-expanded={open}
        aria-label={label}
        title={label}
        onClick={() => {
          setOpen(!open);
          read();
        }}
        className="dbl-ico relative"
      >
        <Icon name="bell" size={18} />
        {unread > 0 && <span className="absolute top-0.5 right-0 min-w-4 bg-accent px-1 text-center text-xs leading-4 font-semibold text-bg">{unread}</span>}
      </button>
      {open && (
        <div role="region" aria-label={t('notice.title')} className="dbl-popup top-full right-0 mt-1 w-96 max-w-[80vw]">
          <div className="flex items-center gap-3 border-b border-border px-4 py-2">
            <h2 className="dbl-px flex-1">{t('notice.title')}</h2>
            {list.length > 0 && (
              <button type="button" onClick={clear} className="text-sm text-text-muted underline">
                {t('notice.clear')}
              </button>
            )}
          </div>
          {list.length === 0 ? (
            <p className="px-4 py-4 text-sm text-text-muted">{t('notice.none')}</p>
          ) : (
            <ul className="dbl-scroll relative max-h-80 overflow-y-auto">
              {list.map((n) => (
                <li key={n.id} className="flex items-start gap-3 border-b border-border px-4 py-3 text-sm last:border-b-0">
                  <span className="mt-1">
                    <NoticeIcon notice={n} size={14} />
                  </span>
                  <span className="min-w-0 flex-1 break-words">
                    {n.text}
                    <span className="block text-xs text-text-muted">{when(n.at)}</span>
                  </span>
                  {n.undo && (
                    <button type="button" onClick={() => void undo(n)} className="dbl-link flex-none">
                      {t('notice.undo')}
                    </button>
                  )}
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}
