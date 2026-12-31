// Die letzten Meldungen von DarkBot, neueste zuerst.
import { useInfiniteQuery, useMutation } from '@tanstack/react-query';
import { useState } from 'react';
import { useT } from '../i18n';
import { darkbotData, loadMessages, markRead, pollIn, toProblem, unlessSlowedDown, type Message } from '../lib/darkbot';
import type { Account } from './DarkbotAccount';
import { Card, Failure, LINK, SECONDARY, Waiting } from './DarkbotParts';
import { useRefocus } from './useRefocus';
import { useWhen } from './useWhen';

/** So viele stehen zuerst da. */
const FIRST = 5;

/** Jede Minute, außer DarkBot bremst. */
const nextLook = ({ state }: { state: { error: unknown } }) => pollIn(60_000, state.error);

export function DarkbotMessages({ account }: { account: Account }) {
  const t = useT();
  const [all, setAll] = useState(false);
  const list = useInfiniteQuery({
    queryKey: [...darkbotData(account), 'messages'],
    queryFn: ({ pageParam }) => loadMessages(pageParam),
    initialPageParam: null as number | null,
    getNextPageParam: (page) => (page.more ? page.messages.at(-1)?.id : undefined),
    refetchInterval: nextLook,
    staleTime: nextLook,
    refetchOnWindowFocus: unlessSlowedDown,
    retry: false,
  });
  // Danach neu lesen: Was gelesen ist, sagt DarkBot.
  const read = useMutation({ mutationFn: markRead, onSuccess: () => list.refetch() });
  const area = useRefocus(`${read.status} ${list.isFetchingNextPage} ${all}`);
  const messages = list.data?.pages.flatMap((p) => p.messages) ?? [];
  const unread = list.data?.pages[0]?.unread ?? 0;
  const shown = all ? messages : messages.slice(0, FIRST);
  // Mit der nächsten Antwort ist ein alter Fehler erledigt.
  const notMarked = read.submittedAt > list.dataUpdatedAt ? read.error : null;
  const error = notMarked ?? (list.isFetchNextPageError ? null : list.error);

  return (
    <Card title={t('darkbot.messages')} ref={area}>
      {unread > 0 && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
          <span className="text-sm text-accent">{t('darkbot.messages.unread', { count: unread })}</span>
          <button type="button" disabled={read.isPending} onClick={() => read.mutate(null)} className={LINK}>
            {t('darkbot.messages.readAll')}
          </button>
        </div>
      )}
      {error != null && <Failure problem={toProblem(error)} reveal={notMarked != null} />}
      {list.isPending && <Waiting>{t('darkbot.loading')}</Waiting>}
      {list.data && messages.length === 0 && <p className="text-sm text-text">{t('darkbot.messages.none')}</p>}
      {shown.length > 0 && (
        <ul className="flex flex-col gap-4">
          {shown.map((m) => (
            <MessageRow key={m.id} message={m} busy={read.isPending} onRead={() => read.mutate([m.id])} />
          ))}
        </ul>
      )}
      {list.isFetchNextPageError && <Failure problem={toProblem(list.error)} />}
      {(all ? list.hasNextPage : messages.length > FIRST) && (
        <button
          type="button"
          disabled={list.isFetchingNextPage}
          onClick={() => (all ? void list.fetchNextPage() : setAll(true))}
          className={`self-start ${SECONDARY}`}
        >
          {t('darkbot.messages.more')}
        </button>
      )}
    </Card>
  );
}

function MessageRow({ message, busy, onRead }: { message: Message; busy: boolean; onRead: () => void }) {
  const t = useT();
  const when = useWhen();
  return (
    <li className="flex flex-col gap-1">
      <p className="flex flex-wrap items-baseline gap-x-3">
        <span className={`min-w-0 break-words ${message.read ? 'text-text-muted' : 'text-text'}`}>{message.title}</span>
        {message.at && <span className="text-xs text-text-muted">{when(message.at)}</span>}
        {!message.read && <span className="text-xs text-accent">{t('darkbot.messages.new')}</span>}
      </p>
      {message.text && <p className="whitespace-pre-line break-words text-sm text-text-muted">{message.text}</p>}
      {!message.read && (
        <button type="button" disabled={busy} onClick={onRead} aria-label={`${t('darkbot.messages.read')}: ${message.title}`} className={`self-start ${LINK}`}>
          {t('darkbot.messages.read')}
        </button>
      )}
    </li>
  );
}
