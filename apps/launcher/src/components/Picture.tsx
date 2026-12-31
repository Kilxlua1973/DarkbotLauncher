// Das Bild eines Profils: eines der eigenen Pixelbilder, das Bild von DarkCraft oder ein eigenes Foto.
import world from '../assets/welt-1280.webp';
import { profilePicture } from '../lib/pictures';
import { pixelPath } from './pixels';

const COLORS = { o: '#FF7186', r: '#FF2D46', m: '#C6183A', d: '#8E0E1F', k: '#4A0D19', w: '#F5F1F2', g: '#ADA2A5' } as const;
/** 16×16 Pixel, jeder Buchstabe eine Farbe aus COLORS. */
const ART = {
  sword: ['.............ww.', '............wow.', '...........wow..', '..........wow...', '.........wow....', '........wow.....', '.......wow......', '..m...wow.......', '..mm.wow........', '...mmmw.........', '...mdmm.........', '..dkm.mm........', '.dkd...m........', '.dd.............', '................', '................'],
  block: ['................', '.......oo.......', '.....oooooo.....', '...oooooooooo...', '.oooooooooooooo.', '.mmoooooooooodd.', '.mmmmoooooodddd.', '.mmmmmmoodddddd.', '.mmmmmmmddddddd.', '.mmmmmmmddddddd.', '.mmmmmmmddddddd.', '.mmmmmmmddddddd.', '...mmmmmddddd...', '.....mmmddd.....', '.......md.......', '................'],
  island: ['................', '......rrrr......', '....rrrrrrrr....', '....rrorrrrr....', '.....rrrrrr.....', '.......kk.......', '.......kk.......', '..wwwwwkkwwwwww.', '..gggggggggggg..', '..dddddddddddd..', '...dddkddddddd..', '....ddddddkd....', '.....dkdddd.....', '......dddd......', '.......dd.......', '................'],
  potion: ['......wwww......', '......w..w......', '.......ww.......', '......w..w......', '......w..w......', '.....w....w.....', '....w......w....', '...wrrrrrrrrw...', '...wrorrrrrrw...', '...wrrrrrorrw...', '...wrrrorrrrw...', '...wrrrrrrrrw...', '....wrrrrrrw....', '.....wwwwww.....', '................', '................'],
  torch: ['................', '.......oo.......', '......owwo......', '.....orwwro.....', '.....orrrro.....', '......orro......', '.......mm.......', '.......dd.......', '.......dk.......', '.......dd.......', '.......kd.......', '.......dd.......', '.......dk.......', '.......dd.......', '................', '................'],
  skull: ['................', '....wwwwwwww....', '...wwwwwwwwww...', '..wwwwwwwwwwww..', '..wwwwwwwwwwww..', '..wkkkwwwwkkkw..', '..wkrkwwwwkrkw..', '..wkkkwwwwkkkw..', '..wwwwwkkwwwww..', '..gwwwwkkwwwwg..', '...gwwwwwwwwg...', '....wwwwwwww....', '....wkwkkwkw....', '....wkwkkwkw....', '................', '................'],
  tower: ['................', '..ww..ww..ww....', '..wwwwwwwwww....', '..gwwwwwwwwg....', '...gggggggg.....', '...wwwwwwww.....', '...wwwkkwww.....', '...wwkrrkww.....', '...wwkrrkww.....', '...wwwwwwww.....', '...wwwwwwww.....', '...wwwkkwww.....', '...wwkddkww.....', '..wwwkddkwww....', '..gggkddkggg....', '................'],
} as const;

export type PixelPicture = keyof typeof ART;
export const PIXEL_PICTURES = Object.keys(ART) as PixelPicture[];
/** So steht ein mitgeliefertes Bild im Profil. */
export const builtinIcon = (name: PixelPicture | 'darkcraft') => `builtin:${name}`;

const LAYERS = Object.fromEntries(
  Object.entries(ART).map(([name, rows]) => [name, Object.entries(COLORS).map(([key, color]) => ({ color, d: pixelPath(rows, key) })).filter((l) => l.d)]),
) as Record<PixelPicture, { color: string; d: string }[]>;

/** Ohne eigenes Bild bekommt jedes Profil eines, das zu ihm passt und immer dasselbe bleibt. */
export function defaultPicture(p: { id?: string; loader: string; server?: string | null; pack?: unknown }): PixelPicture {
  if (p.pack) return 'island';
  if (p.server) return 'tower';
  return p.loader === 'vanilla' ? 'block' : 'sword';
}

interface Pictured {
  id: string;
  loader: string;
  icon?: string | null;
  server?: string | null;
  pack?: unknown;
}

/** Welches Pixelbild ein Profil zeigt; null: ein eigenes Foto oder das Bild von DarkCraft. */
export function pixelPicture(profile: Pictured): PixelPicture | null {
  const { icon } = profile;
  if (!icon) return defaultPicture(profile);
  if (!icon.startsWith('builtin:')) return null;
  const name = icon.slice('builtin:'.length);
  return name === 'darkcraft' ? null : name in ART ? (name as PixelPicture) : defaultPicture(profile);
}

interface Props {
  profile: Pictured;
  size?: number;
  className?: string;
}

export function Picture({ profile, size = 56, className }: Props) {
  const name = pixelPicture(profile);
  if (name) return <PixelArt name={name} size={size} className={className} />;
  if (profile.icon === builtinIcon('darkcraft')) return <Frame size={size} className={className} world />;
  return (
    <Frame size={size} className={className}>
      <img src={profilePicture(profile.id, profile.icon ?? '')} alt="" />
    </Frame>
  );
}

export function PixelArt({ name, size = 56, className }: { name: PixelPicture; size?: number; className?: string }) {
  return (
    <Frame size={size} className={className}>
      <svg viewBox="-2 -2 20 20" className="size-full" shapeRendering="crispEdges">
        {LAYERS[name].map((l) => (
          <path key={l.color} d={l.d} fill={l.color} />
        ))}
      </svg>
    </Frame>
  );
}

export function Frame({ size, className = '', world: photo = false, children }: { size: number; className?: string; world?: boolean; children?: React.ReactNode }) {
  const side = `calc(${size} * var(--u))`;
  const background = photo ? { backgroundImage: `url(${world})`, backgroundSize: '240%', backgroundPosition: '78% 40%' } : {};
  return (
    <span aria-hidden="true" className={`dbl-picture ${className}`} style={{ width: side, height: side, ...background }}>
      {children}
    </span>
  );
}
