// Bild einer Mod oder eines Pakets: das von Modrinth, das aus der Datei oder der Anfangsbuchstabe.
import { useState } from 'react';
import { Frame } from '../Picture';

export function ContentPicture({ sources, name, size = 38 }: { sources: (string | null | undefined)[]; name: string; size?: number }) {
  const there = sources.filter((s): s is string => Boolean(s));
  const [broken, setBroken] = useState<readonly string[]>([]);
  const src = there.find((s) => !broken.includes(s));
  return (
    <Frame size={size}>
      {src ? (
        <img src={src} alt="" loading="lazy" decoding="async" onError={() => setBroken((b) => [...b, src])} />
      ) : (
        <span className="dbl-px uppercase">{(name.match(/[\p{L}\p{N}]/u)?.[0] ?? '?').normalize('NFKD').charAt(0)}</span>
      )}
    </Frame>
  );
}
