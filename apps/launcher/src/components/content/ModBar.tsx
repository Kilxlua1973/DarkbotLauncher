// Zeile auf der Startseite: welche Mods im gewählten Profil dabei sind. Aufgeklappt steht die ganze Liste
// da, „Ändern“ führt zum Reiter „Mods“. Hier wird nur gelesen, was auf der Platte liegt: Modrinth fragt
// erst der Reiter selbst nach unbekannten Dateien.
import { useQuery } from '@tanstack/react-query';
import { useRef, useState } from 'react';
import { useT } from '../../i18n';
import { contentKey, listContent, type ContentItem, type Place } from '../../lib/content';
import type { InstanceView } from '../../lib/game';
import { modPicture } from '../../lib/pictures';
import { isTauri } from '../../lib/tauri';
import { useNav } from '../../stores/navigation';
import { Icon } from '../Icon';
import { useDismiss } from '../ui';
import { ContentPicture } from './ContentPicture';
import { itemName, itemVersion } from './ContentTab';

/** So viele Bilder stehen in der Zeile, der Rest als „+14“. */
const SHOWN = 8;

const pictureOf = (profile: string, i: ContentItem) => (i.icon ? modPicture(profile, i.icon) : undefined);
/** Zuerst das Bild aus der Datei: Das gibt es auch ohne Internet. */
const ModPicture = ({ profile, item, size }: { profile: string; item: ContentItem; size: number }) => (
  <ContentPicture sources={[pictureOf(profile, item), item.origin?.iconUrl]} name={itemName(item)} size={size} />
);

export function ModBar({ profile }: { profile: InstanceView }) {
  const t = useT();
  const go = useNav((s) => s.go);
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useDismiss(box, open, () => setOpen(false));
  // Ohne Mod-Loader liest Minecraft keine Mods, auch wenn welche im Ordner liegen.
  const moddable = profile.loader !== 'vanilla';
  const place: Place = { id: profile.id, kind: 'mod', world: null };
  const list = useQuery({ queryKey: contentKey(place), queryFn: () => listContent(place), enabled: moddable && isTauri() });
  if (!moddable || list.isPending) return null;

  const all = list.data?.items ?? [];
  const on = all.filter((i) => i.enabled && !i.wrongLoader);
  // Was ein Bild hat, zuerst; sonst bleibt die Reihenfolge der Liste.
  const hasPicture = (i: ContentItem) => Boolean(i.icon ?? i.origin?.iconUrl);
  const front = [...on.filter(hasPicture), ...on.filter((i) => !hasPicture(i))].slice(0, SHOWN);
  const text = !list.data ? t('modBar.unreadable') : on.length === 0 ? t('modBar.none') : on.length === 1 ? t('modBar.one') : t('modBar.many', { n: on.length });

  return (
    <div ref={box} role="group" aria-label={t('modBar.title', { name: profile.name })} className="dbl-row dbl-modbar">
      {all.length > 0 ? (
        <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="dbl-modbar__open">
          <Icon name="down" size={12} className={`text-text-muted ${open ? 'rotate-180' : ''}`} />
          {front.length > 0 && (
            <span aria-hidden="true" className="dbl-modbar__pictures">
              {front.map((i) => (
                <ModPicture key={i.file} profile={profile.id} item={i} size={28} />
              ))}
              {on.length > front.length && <span className="dbl-modbar__more">+{on.length - front.length}</span>}
            </span>
          )}
          <span className="min-w-0 truncate">{text}</span>
        </button>
      ) : (
        <p className="dbl-modbar__open">
          <Icon name="mods" size={14} />
          <span className="min-w-0 truncate">{text}</span>
        </p>
      )}
      <button type="button" aria-label={t('modBar.changeOf', { name: profile.name })} onClick={() => go('profile', { profile: profile.id, tab: 'mods' })} className="dbl-modbar__change">
        <Icon name="pencil" size={13} />
        {t('modBar.change')}
      </button>

      {open && all.length > 0 && (
        <div role="region" aria-label={t('modBar.title', { name: profile.name })} tabIndex={0} className="dbl-popup dbl-modbar__list">
          <ul className="grid grid-cols-1 gap-1">
            {all.map((i) => (
              <li key={i.file} className={`flex items-center gap-3 px-2 py-1 text-sm ${on.includes(i) ? '' : 'text-text-muted'}`}>
                <span className={on.includes(i) ? '' : 'opacity-50'}>
                  <ModPicture profile={profile.id} item={i} size={28} />
                </span>
                <span className="min-w-0 flex-1 truncate">{itemName(i)}</span>
                <span className="max-w-40 flex-none truncate text-xs text-text-muted">{!i.enabled ? t('content.off') : i.wrongLoader ? t('modBar.wrongLoader') : itemVersion(i)}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
