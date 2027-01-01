// Bilder von der Platte, über die eigene Adresse des Launchers (siehe pictures.rs). Rust gibt nur her,
// was zu einem Profil gehört.
import { isTauri } from './tauri';

type What = 'profil' | 'welt' | 'klein' | 'foto' | 'mod' | 'paket' | 'skin' | 'cape' | 'hintergrund';

/** WebView2 (Windows) kennt eigene Adressen nur als http://<name>.localhost. */
const base = () => (navigator.userAgent.includes('Windows') ? 'http://dbl-bild.localhost' : 'dbl-bild://localhost');

function address(what: What, id: string, name: string): string | undefined {
  return isTauri() && name ? `${base()}/${what}/${id}/${encodeURIComponent(name)}` : undefined;
}

export const profilePicture = (id: string, file: string) => address('profil', id, file);
export const worldPicture = (id: string, folder: string) => address('welt', id, folder);
export const shotSmall = (id: string, file: string) => address('klein', id, file);
export const shotLarge = (id: string, file: string) => address('foto', id, file);
export const modPicture = (id: string, icon: string) => address('mod', id, icon);
export const packPicture = (id: string, file: string) => address('paket', id, file);
/** Eigenes Bild der Startseite. */
export const backgroundPicture = (name: string) => address('hintergrund', '-', name);
/** Ein Skin aus der eigenen Sammlung. */
export const skinPicture = (skin: string) => address('skin', '-', skin);
/** Ein eigenes Cape. */
export const capePicture = (cape: string) => address('cape', '-', cape);
