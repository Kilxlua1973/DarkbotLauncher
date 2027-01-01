// Capes: links die Figur von hinten, rechts alle zum Auswählen. Die eigenen liegen nur auf diesem
// Computer, und nur man selbst sieht sie im Spiel. Die vom Minecraft-Konto sehen alle.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { open as pickFile, save as pickTarget } from '@tauri-apps/plugin-dialog';
import { useState } from 'react';
import { CapePicture, Figure3D, type Look } from '../components/Figure';
import { useGameErrorText } from '../components/gameText';
import { Icon } from '../components/Icon';
import { useProfileActions } from '../components/profiles/useProfiles';
import { Alert, Menu, Pick, SearchField, Tabs, Waiting } from '../components/ui';
import { useFileDrop } from '../components/useFileDrop';
import { NewCape, type RawCape } from '../components/wardrobe/NewCape';
import { RenameDialog } from '../components/wardrobe/RenameDialog';
import { useOwnCapes, useWardrobe } from '../components/wardrobe/useWardrobe';
import { WardrobePage } from '../components/wardrobe/WardrobePage';
import { useT } from '../i18n';
import type { AccountSummary } from '../lib/accounts';
import { drawTemplate, openPicture, type Drawn } from '../lib/capeArt';
import { addCape, CAPES_KEY, deleteCape, favourCape, renameCape, restoreCape, saveCapeTemplate, wearOwnCape, type OwnCape, type OwnCapes } from '../lib/capes';
import { readPicture } from '../lib/content';
import { companionVersions } from '../lib/instance';
import { capePicture } from '../lib/pictures';
import { wardrobeKey, wearCape } from '../lib/skins';
import { useAuth } from '../stores/auth';
import { notify } from '../stores/notices';

const TABS = ['all', 'own', 'favourites', 'minecraft'] as const;
type Tab = (typeof TABS)[number];

interface Item {
  id: string;
  name: string;
  src: string;
  /** Ein eigenes; sonst gehört es dem Minecraft-Konto. */
  own: OwnCape | null;
  wings: boolean;
}

/** Steht für „Kein Cape“. */
const NONE = '';

export function Capes() {
  return <WardrobePage title={useT()('nav.capes')} Content={Collection} />;
}

function Collection({ account }: { account: AccountSummary | null }) {
  const t = useT();
  const qc = useQueryClient();
  const errText = useGameErrorText();
  const { run } = useProfileActions();
  const openLogin = useAuth((s) => s.open);
  const own = useOwnCapes();
  const { asked, worn, cape: accountCape } = useWardrobe(account);
  const inGame = useQuery({ queryKey: ['companion'], queryFn: companionVersions, staleTime: Infinity }).data ?? [];
  const [tab, setTab] = useState<Tab>('all');
  const [query, setQuery] = useState('');
  const [sort, setSort] = useState<'new' | 'name'>('new');
  // Was gerade angesehen wird; `null`: was man an sich selbst sieht.
  const [shown, setShown] = useState<string | null>(null);
  const [front, setFront] = useState(false);
  const [wings, setWings] = useState(false);
  const [raws, setRaws] = useState<RawCape[]>([]);
  const [renaming, setRenaming] = useState<OwnCape | null>(null);

  const mine: Item[] = (own.data?.capes ?? []).map((c) => ({ id: c.id, name: c.name, src: capePicture(c.id) ?? '', own: c, wings: c.wings }));
  const given: Item[] = worn.capes.map((c) => ({ id: c.id, name: c.name, src: c.url, own: null, wings: true }));
  const favourites = new Set(own.data?.favourites);
  const byTab: Record<Tab, Item[]> = { all: [...mine, ...given], own: mine, favourites: [...mine, ...given].filter((c) => favourites.has(c.id)), minecraft: given };
  const found = byTab[tab].filter((c) => c.name.toLowerCase().includes(query.trim().toLowerCase()));
  if (sort === 'name') found.sort((a, b) => a.name.localeCompare(b.name));

  const mineOn = mine.find((c) => c.id === own.data?.worn) ?? null;
  const givenOn = given.find((_, n) => worn.capes[n]?.worn) ?? null;
  const on = mineOn ?? givenOn;
  const item = shown === null ? on : (byTab.all.find((c) => c.id === shown) ?? null);
  const look: Look = { skin: worn.skinUrl, model: worn.skinModel, cape: item?.src ?? (shown === null ? accountCape : null), wings: wings && item?.wings === true };
  const title = item?.name ?? t('capes.none');

  const keep = (all: OwnCapes) => qc.setQueryData(CAPES_KEY, all);
  const change = useMutation({
    mutationFn: (work: () => Promise<string>) => work(),
    onSuccess: (text) => {
      setShown(null);
      notify(text);
    },
    onError: (e) => notify(errText(e), { bad: true }),
  });
  const setOwn = async (id: string | null) => keep(await wearOwnCape(id));
  const setGiven = async (id: string | null) => account && qc.setQueryData(wardrobeKey(account.id), await wearCape(account.id, id));
  const put = (c: Item | null) =>
    change.mutate(async () => {
      if (c?.own) {
        await setOwn(c.id);
      } else {
        // Zuerst Minecraft: Lehnt es ab, bleibt alles, wie es ist.
        if (givenOn?.id !== c?.id) await setGiven(c?.id ?? null);
        if (mineOn) await setOwn(null);
      }
      return c ? t('capes.worn', { name: c.name }) : t('capes.off');
    });
  const takeOff = (c: Item) =>
    change.mutate(async () => {
      await (c.own ? setOwn(null) : setGiven(null));
      return c.own && givenOn ? t('capes.back', { name: givenOn.name }) : t('capes.off');
    });

  const favour = (c: Item) => void run(async () => keep(await favourCape(c.id, !favourites.has(c.id))));
  const remove = (c: OwnCape) =>
    run(async () => {
      const [wasOn, wasFavourite] = [own.data?.worn === c.id, favourites.has(c.id)];
      keep(await deleteCape(c.id));
      notify(t('skins.removed', { name: c.name }), { undo: async () => keep(await restoreCape(c, wasOn, wasFavourite)) });
    });

  /** Eines nach dem anderen; was kein Bild ist, hält die übrigen nicht auf. */
  const add = async (paths: string[]) => {
    for (const path of paths)
      await run(async () => {
        const source = await readPicture(path);
        const image = await openPicture(source).catch(() => null);
        if (!image) return void notify(t('launchError.PICTURE_INVALID'), { bad: true });
        const name = (path.split(/[\\/]/).pop() ?? '').replace(/\.[^.]+$/, '').slice(0, 40);
        setRaws((all) => [...all, { name, image }]);
      });
  };
  const upload = () =>
    run(async () => void (await add([(await pickFile({ multiple: true, filters: [{ name: t('picture.files'), extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'] }] })) ?? []].flat())));
  const over = useFileDrop((paths) => void add(paths), raws.length === 0 && renaming === null);
  const [saving, setSaving] = useState(false);
  const saveNew = async (name: string, cape: Drawn, wear: boolean) => {
    setSaving(true);
    const ok = await run(async () => {
      let all = await addCape(name, cape.data, cape.wings);
      const id = all.capes[0]?.id ?? null;
      if (wear) all = await wearOwnCape(id);
      keep(all);
      setShown(wear ? null : id);
      setQuery('');
      if (tab !== 'own') setTab('all');
      notify(t(wear ? 'capes.worn' : 'capes.saved', { name }));
    });
    setSaving(false);
    if (ok) setRaws((all) => all.slice(1));
  };
  const template = (scale: number) =>
    void run(async () => {
      const path = await pickTarget({ defaultPath: `${t('capes.templateFile')}-${64 * scale}x${32 * scale}.png`, filters: [{ name: 'PNG', extensions: ['png'] }] });
      if (!path) return;
      await saveCapeTemplate(path, drawTemplate(scale, { outside: t('capes.template.outside'), inside: t('capes.template.inside'), wingOut: t('capes.template.wingOut'), wingIn: t('capes.template.wingIn') }));
      notify(t('capes.templateSaved'));
    });

  const nothing = query.trim() !== '' ? t('content.nothingHere') : tab === 'favourites' ? t('capes.noFavourites') : tab === 'minecraft' ? t('capes.noneOwned') : null;
  const asksMinecraft = tab === 'all' || tab === 'minecraft';
  return (
    <>
      <div className="dbl-stage @[50rem]/main:sticky @[50rem]/main:top-0">
        <h2 className="dbl-px w-full truncate">{title}</h2>
        <Figure3D look={look} height={318} behind={!front} label={t('skins.figure', { name: title })} />
        <p className="text-xs text-text-muted">{t('skins.turnHint')}</p>
        <div className="flex w-full flex-wrap justify-center gap-1">
          <button type="button" onClick={() => setFront(!front)} className="dbl-btn dbl-btn--second dbl-btn--small">
            <Icon name="refresh" size={12} />
            {t(front ? 'skins.behind' : 'skins.front')}
          </button>
          {item?.wings && (
            <button type="button" aria-pressed={wings} onClick={() => setWings(!wings)} className="dbl-btn dbl-btn--second dbl-btn--small">
              <Icon name={wings ? 'cape' : 'wings'} size={12} />
              {t(wings ? 'capes.asCape' : 'capes.asWings')}
            </button>
          )}
        </div>
        {item && item.id !== on?.id ? (
          <button type="button" disabled={change.isPending} onClick={() => put(item)} className="dbl-btn dbl-btn--glow">
            <Icon name="check" size={12} />
            {t('capes.wear')}
          </button>
        ) : on ? (
          <button type="button" disabled={change.isPending} onClick={() => (item ? takeOff(item) : put(null))} className="dbl-btn dbl-btn--second">
            <Icon name="close" size={11} />
            {t('capes.takeOff')}
          </button>
        ) : (
          <p className="text-center text-sm text-text-muted">{t('capes.choose')}</p>
        )}
        {item && (
          <p className="text-center text-xs text-text-muted">
            {item.own ? t('capes.onlyYou') : t('capes.everyone')}
            {item.own && inGame.length > 0 && ` ${t('capes.where', { versions: inGame.join(', ') })}`}
            {item.own && givenOn && ` ${t('capes.others', { name: givenOn.name })}`}
          </p>
        )}
      </div>

      <div className="grid min-w-0 grid-cols-1 content-start gap-4">
        <div className="flex flex-wrap items-center gap-2">
          <SearchField label={t('capes.search')} value={query} onChange={setQuery} className="dbl-field--small min-w-44 flex-1" />
          <Pick label={t('profiles.sort')} short value={sort} onChange={(e) => setSort(e.target.value as 'new' | 'name')}>
            <option value="new">{t('content.sort.new')}</option>
            <option value="name">{t('content.sort.name')}</option>
          </Pick>
          <Menu
            icon="export"
            label={t('capes.template')}
            items={[
              { icon: 'cape', label: t('capes.template.small'), run: () => template(1) },
              { icon: 'picture', label: t('capes.template.big'), run: () => template(16) },
            ]}
          />
          <button type="button" onClick={() => void upload()} className="dbl-btn">
            <Icon name="import" size={13} />
            {t('capes.upload')}
          </button>
        </div>
        <Tabs id="capes" label={t('nav.capes')} value={tab} options={TABS.map((id) => ({ id, label: t(`capes.tab.${id}`), count: byTab[id].length }))} onChange={setTab} />
        <div id="capes-panel" role="tabpanel" aria-labelledby={`capes-${tab}`} className="grid grid-cols-1 gap-4">
          {own.error != null && <Alert>{errText(own.error)}</Alert>}
          <ul className="dbl-cards">
            {tab !== 'favourites' && query.trim() === '' && (
              <li className={`dbl-card ${!item && !look.cape ? 'dbl-card--on' : ''}`}>
                <button type="button" aria-pressed={!item && !look.cape} onClick={() => setShown(NONE)} className="dbl-card__main dbl-card__main--cape">
                  <span className="dbl-cape-none" aria-hidden="true" />
                  <span>{t('capes.none')}</span>
                  <small>{' '}</small>
                </button>
              </li>
            )}
            {found.map((c) => (
              <li key={c.id} className={`dbl-card ${item?.id === c.id ? 'dbl-card--on' : ''}`}>
                <button type="button" aria-pressed={item?.id === c.id} onClick={() => setShown(c.id)} className="dbl-card__main dbl-card__main--cape">
                  <CapePicture src={c.src} height={80} />
                  <span className="w-full truncate text-center">{c.name}</span>
                  <small>{c.id === on?.id ? t('capes.isWorn') : c.id === givenOn?.id ? t('capes.forOthers') : ' '}</small>
                </button>
                <button
                  type="button"
                  aria-pressed={favourites.has(c.id)}
                  aria-label={t('capes.favourite', { name: c.name })}
                  title={t(favourites.has(c.id) ? 'capes.unfavour' : 'capes.favour')}
                  onClick={() => favour(c)}
                  className="dbl-ico absolute top-1 left-1"
                >
                  <Icon name={favourites.has(c.id) ? 'heart' : 'heartline'} size={13} />
                </button>
                {c.own && (
                  <div className="absolute top-1 right-1">
                    <Menu
                      small
                      label={t('content.menuOf', { name: c.name })}
                      items={[
                        { icon: 'pencil', label: t('skins.rename'), run: () => setRenaming(c.own) },
                        { icon: 'trash', label: t('instances.delete'), run: () => c.own && void remove(c.own), bad: true },
                      ]}
                    />
                  </div>
                )}
              </li>
            ))}
            {(tab === 'all' || tab === 'own') && query.trim() === '' && (
              <li>
                <button type="button" onClick={() => void upload()} className={`dbl-card dbl-card--new dbl-card--cape ${over ? 'dbl-drop--over' : ''}`}>
                  <Icon name="plus" size={22} />
                  <span>{t('capes.drop')}</span>
                </button>
              </li>
            )}
          </ul>
          {asksMinecraft && !account ? (
            <div className="flex flex-wrap items-center gap-3">
              <p className="text-sm text-text-muted">{t('capes.signIn')}</p>
              <button type="button" onClick={openLogin} className="dbl-btn dbl-btn--second dbl-btn--small">
                {t('account.signIn')}
              </button>
            </div>
          ) : asksMinecraft && asked.isLoading ? (
            <Waiting />
          ) : asksMinecraft && asked.error ? (
            <div className="flex flex-wrap items-center gap-3">
              <Alert>{errText(asked.error)}</Alert>
              <button type="button" onClick={() => void asked.refetch()} className="dbl-btn dbl-btn--second dbl-btn--small">
                {t('login.retry')}
              </button>
            </div>
          ) : (
            found.length === 0 && nothing && <p className="text-sm text-text-muted">{nothing}</p>
          )}
        </div>
      </div>
      {raws[0] && (
        <NewCape key={`${raws[0].name}-${raws.length}`} raw={raws[0]} look={look} busy={saving} onSave={(...c) => void saveNew(...c)} onClose={() => setRaws((all) => all.slice(1))} />
      )}
      {renaming && <RenameDialog name={renaming.name} onClose={() => setRenaming(null)} onSave={(name) => void run(async () => keep(await renameCape(renaming.id, name)))} />}
    </>
  );
}
