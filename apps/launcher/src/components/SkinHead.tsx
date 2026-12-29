// Kopf aus dem Minecraft-Skin (Gesicht + Hut-Ebene), pixelgenau ohne Weichzeichnen.
// Der Skin kommt direkt von textures.minecraft.net (offiziell), kein Fremddienst.
//
// Ein Skin ist 64×64 px; das Gesicht liegt bei (8,8), die Hut-Ebene bei (40,8), je 8×8.
// Wir vergrößern das ganze Bild auf das 8-Fache der Kopfgröße und verschieben es so,
// dass nur das 8×8-Feld sichtbar ist.

interface Props {
  skinUrl: string | null;
  size?: number;
  name: string;
}

const isOfficialSkin = (url: string) => url.startsWith('https://textures.minecraft.net/');

export function SkinHead({ skinUrl, size = 32, name }: Props) {
  const box = { width: size, height: size };
  if (!skinUrl || !isOfficialSkin(skinUrl)) {
    // Platzhalter: schlichter Pixelkopf in Markenfarben
    return (
      <span role="img" aria-label={name} className="pixelated inline-block shrink-0 rounded-sm bg-primary" style={box}>
        <svg viewBox="0 0 8 8" width={size} height={size} shapeRendering="crispEdges" aria-hidden="true">
          <path d="M1 3h2v1H1z M5 3h2v1H5z M3 5h2v1H3z" fill="#0B0A12" />
        </svg>
      </span>
    );
  }
  const layer = (x: number, y: number) => ({
    ...box,
    backgroundImage: `url("${skinUrl}")`,
    backgroundSize: `${size * 8}px ${size * 8}px`,
    backgroundPosition: `-${x * size}px -${y * size}px`,
    imageRendering: 'pixelated' as const,
  });
  return (
    <span role="img" aria-label={name} className="relative inline-block shrink-0 overflow-hidden rounded-sm" style={box}>
      <span className="absolute inset-0" style={layer(1, 1)} data-testid="skin-face" />
      <span className="absolute inset-0" style={layer(5, 1)} />
    </span>
  );
}
