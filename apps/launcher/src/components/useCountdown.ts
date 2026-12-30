import { useEffect, useState } from 'react';

const unixNow = () => Math.floor(Date.now() / 1000);

/** Seconds left until `until` (Unix seconds), counting down. 0 without a goal. */
export function useCountdown(until: number | undefined): number {
  const [now, setNow] = useState(unixNow);
  useEffect(() => {
    if (!until) return;
    const tick = () => setNow(unixNow());
    tick();
    const timer = setInterval(tick, 1000);
    return () => clearInterval(timer);
  }, [until]);
  return until ? Math.max(0, until - now) : 0;
}

export const mmss = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
