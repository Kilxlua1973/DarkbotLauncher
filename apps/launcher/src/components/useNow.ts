import { useEffect, useState } from 'react';

const seconds = () => Math.floor(Date.now() / 1000);

/** Unix-Sekunden, die weiterlaufen: für „vor 5 Minuten“ und die Uhr eines laufenden Spiels. */
export function useNow(every: number, active = true): number {
  const [now, setNow] = useState(seconds);
  useEffect(() => {
    if (!active) return;
    setNow(seconds());
    const timer = setInterval(() => setNow(seconds()), every * 1000);
    return () => clearInterval(timer);
  }, [every, active]);
  return now;
}
