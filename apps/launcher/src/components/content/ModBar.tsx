// Zeile auf der Startseite: welche Mods im gewählten Profil dabei sind. Aufgeklappt steht die ganze Liste
// da, „Ändern“ führt zum Reiter „Mods“. Hier wird nur gelesen, was auf der Platte liegt: Mit Modrinth
// spricht erst der Reiter selbst.
import { useMutation, useQuery } from '@tanstack/react-query';
import { useRef, useState } from 'react';
import { useT } from '../../i18n';
import { contentKey, inPack, listContent, setContentEnabled, type ContentItem, type Place } from '../../lib/content';
import type { InstanceView } from '../../lib/game';
import { modPicture } from '../../lib/pictures';
import { isTauri } from '../../lib/tauri';
import { useDownloads } from '../../stores/downloads';
import { useGame } from '../../stores/game';
import { useNav } from '../../stores/navigation';
import { Icon } from '../Icon';
import { useProfileActions } from '../profiles/useProfiles';
import { Switch, useDismiss } from '../ui';
import { ContentPicture } from './ContentPicture';
import { itemName, itemVersion } from './ContentTab';
import { useInstall } from './useInstall';

/** So viele Bilder stehen in der Zeile, der Rest als „+16“. */
const SHOWN = 6;

const pictureOf = (profile: string, i: ContentItem) => (i.icon ? modPicture(profile, i.icon) : undefined);
/** Nur das Bild aus der Datei: Das gibt es auch ohne Internet. Sonst steht der Anfangsbuchstabe da. */
const ModPicture = ({ profile, item, size }: { profile: string; item: ContentItem; size: number }) => (
  <ContentPicture sources={[pictureOf(profile, item)]} name={itemName(item)} size={size} />
);

export function ModBar({ profile }: { profile: InstanceView }) {
  const t = useT();
  const go = useNav((s) => s.go);
  const [open, setOpen] = useState(false);
  const { run } = useProfileActions();
  const { refresh } = useInstall();
  // Mods tauscht man nicht unter einem laufenden Spiel aus, und nicht, während noch welche dazukommen.
  const playing = useGame((s) => s.slots[profile.id]?.status === 'running') || profile.running;
  const locked = useDownloads((s) => s.running && s.instance === profile.id) || playing;
  const box = useRef<HTMLDivElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const region = useRef<HTMLDivElement>(null);
  useDismiss(box, open, () => {
    // Wer in der Liste stand, steht danach wieder auf dem Knopf und nicht am Anfang der Seite.
    if (region.current?.contains(document.activeElement)) toggle.current?.focus();
    setOpen(false);
  });
  // Ohne Mod-Loader liest Minecraft keine Mods, auch wenn welche im Ordner liegen.
  const moddable = profile.loader !== 'vanilla';
  const place: Place = { id: profile.id, kind: 'mod', world: null };
  const list = useQuery({ queryKey: contentKey(place), queryFn: () => listContent(place), enabled: moddable && isTauri() });
  const turn = useMutation({
    mutationFn: async ({ file, enabled }: ContentItem) => {
      await run(() => setContentEnabled(place, file, !enabled));
      await refresh(profile.id);
    },
  });
  if (!moddable || list.isPending) return null;

  const all = list.data?.items ?? [];
  const on = all.filter((i) => i.enabled && !i.wrongLoader);
  // Was ein Bild hat, zuerst; sonst bleibt die Reihenfolge der Liste.
  const front = [...on.filter((i) => i.icon), ...on.filter((i) => !i.icon)].slice(0, SHOWN);
  // Das Paket gibt es nur für Fabric.
  const ours = profile.loader === 'fabric' ? on.filter(inPack).length : 0;
  const text = !list.data
    ? t('modBar.unreadable')
    : on.length === 0
      ? t('modBar.none')
      : ours > 1
        ? t(ours === on.length ? 'modBar.pack' : 'modBar.mixed', { n: on.length, ours })
        : on.length === 1
          ? t('modBar.one')
          : t('modBar.many', { n: on.length });

  return (
    <div ref={box} role="group" aria-label={t('modBar.title', { name: profile.name })} className="dbl-row dbl-modbar">
      {all.length > 0 ? (
        <button ref={toggle} type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="dbl-modbar__open">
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
        <span className="dbl-modbar__word">{t('modBar.change')}</span>
      </button>

      {open && all.length > 0 && (
        <div ref={region} role="region" aria-label={t('modBar.title', { name: profile.name })} tabIndex={0} className="dbl-popup dbl-modbar__list">
          <ul className="grid grid-cols-1 gap-1">
            {all.map((i) => (
              <li key={i.file.replace(/\.disabled$/, '')} className={`flex items-center gap-3 px-2 py-1 text-sm ${on.includes(i) ? '' : 'text-text-muted'}`}>
                <span className={on.includes(i) ? '' : 'opacity-50'}>
                  <ModPicture profile={profile.id} item={i} size={28} />
                </span>
                <span className="min-w-0 flex-1 truncate">{itemName(i)}</span>
                <span className="max-w-40 flex-none truncate text-xs text-text-muted">{!i.enabled ? t('content.off') : i.wrongLoader ? t('modBar.wrongLoader') : itemVersion(i)}</span>
                <Switch label={t('content.enabled', { name: itemName(i) })} checked={i.enabled} disabled={locked} onChange={() => !turn.isPending && turn.mutate(i)} />
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
