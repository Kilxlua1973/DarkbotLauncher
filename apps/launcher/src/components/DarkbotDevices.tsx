// Alle Geräte, die am DarkBot-Konto angemeldet sind, und „Abmelden“ für jedes.
import { useMutation, useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useT } from '../i18n';
import { darkbotData, endDevice, loadDevices, pollIn, toProblem, unlessSlowedDown, type Device } from '../lib/darkbot';
import { useDarkbotLogin } from '../stores/darkbotLogin';
import type { Account } from './DarkbotAccount';
import { Card, ConfirmSignOut, Failure, LINK, SECONDARY, Waiting } from './DarkbotParts';
import { useRefocus } from './useRefocus';
import { useWhen } from './useWhen';

const SYSTEMS: Record<string, string> = { android: 'Android', ios: 'iOS', web: 'Web' };

/** `onSignOut`: Diesen Launcher abmelden. Die Rückfrage dazu steht in der Karte des Kontos. */
export function DarkbotDevices({ account, onSignOut }: { account: Account; onSignOut: () => void }) {
  const t = useT();
  const signingOut = useDarkbotLogin((s) => s.signingOut);
  const [asking, setAsking] = useState<string | null>(null);
  // Kein Takt: Hier ändert sich selten etwas. Neu gelesen wird beim Öffnen und nach dem Abmelden.
  const list = useQuery({
    queryKey: [...darkbotData(account), 'devices'],
    queryFn: loadDevices,
    staleTime: ({ state }) => pollIn(60_000, state.error),
    refetchOnWindowFocus: unlessSlowedDown,
    retry: false,
  });
  const end = useMutation({
    mutationFn: endDevice,
    // Auch nach einem Fehler: Vielleicht ist das Gerät längst weg.
    onSettled: () => list.refetch(),
    onSuccess: () => setAsking(null),
  });
  const ask = (id: string | null) => {
    end.reset();
    setAsking(id);
  };
  const area = useRefocus(`${asking} ${end.status}`);
  const error = end.error ?? list.error;

  return (
    <Card title={t('darkbot.devices')} ref={area}>
      {error != null && (
        <Failure problem={toProblem(error)} reveal={end.error != null}>
          {(waiting) =>
            !list.data && (
              <button type="button" disabled={waiting || list.isFetching} onClick={() => void list.refetch()} className={SECONDARY}>
                {t('login.retry')}
              </button>
            )
          }
        </Failure>
      )}
      {list.isPending && <Waiting>{t('darkbot.loading')}</Waiting>}
      {list.data && (
        <ul className="flex flex-col gap-4">
          {list.data.map((device) => (
            <DeviceRow
              key={device.id}
              device={device}
              asking={asking === device.id}
              busy={end.isPending || (device.current && signingOut)}
              onAsk={() => (device.current ? onSignOut() : ask(device.id))}
              onYes={() => end.mutate(device.id)}
              onNo={() => ask(null)}
            />
          ))}
        </ul>
      )}
    </Card>
  );
}

interface RowProps {
  device: Device;
  asking: boolean;
  busy: boolean;
  onAsk: () => void;
  onYes: () => void;
  onNo: () => void;
}

function DeviceRow({ device, asking, busy, onAsk, onYes, onNo }: RowProps) {
  const t = useT();
  const when = useWhen();
  const name = device.name ?? t('darkbot.devices.unnamed');
  const facts = [
    SYSTEMS[device.platform],
    device.appVersion && `Version ${device.appVersion}`,
    device.lastSeenAt && t('darkbot.devices.lastSeen', { time: when(device.lastSeenAt) }),
  ];
  return (
    <li className="flex flex-col gap-2">
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <p className="flex flex-wrap items-baseline gap-x-3">
            <span className="min-w-0 break-words text-text">{name}</span>
            {device.current && <span className="text-xs text-accent">{t('darkbot.devices.this')}</span>}
          </p>
          <p className="text-xs text-text-muted">{facts.filter(Boolean).join(' · ')}</p>
        </div>
        {!asking && (
          <button type="button" disabled={busy} onClick={onAsk} aria-label={`${t('darkbot.signOut')}: ${name}`} className={LINK}>
            {t('darkbot.signOut')}
          </button>
        )}
      </div>
      {asking && (
        <ConfirmSignOut text={t('darkbot.devices.confirm', { name })} busy={busy} onYes={onYes} onNo={onNo} />
      )}
    </li>
  );
}
