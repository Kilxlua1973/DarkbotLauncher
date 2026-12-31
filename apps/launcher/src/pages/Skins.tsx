// Skins und Umhänge: links die Figur in 3D, rechts die eigene Sammlung und die Umhänge des Kontos.
// Was hier angezogen wird, gilt für das Minecraft-Konto, also auf jedem Server.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { open as pickFile } from '@tauri-apps/plugin-dialog';
import { useState } from 'react';
import { CapePicture, Figure3D, FigureFlat, type Look } from '../components/Figure';
import { useGameErrorText } from '../components/gameText';
import { Header } from '../components/Header';
import { Icon } from '../components/Icon';
import { useProfileActions } from '../components/profiles/useProfiles';
import { Alert, Choice, Dialog, Labelled, Menu, SearchField, Waiting } from '../components/ui';
import { useAccount } from '../components/useAccount';
import { useFileDrop } from '../components/useFileDrop';
import { useT } from '../i18n';
import type { AccountSummary } from '../lib/accounts';
import { readPicture } from '../lib/content';
import { skinPicture } from '../lib/pictures';
import {
  addSkinFile,
  addWornSkin,
  changeSkin,
  deleteSkin,
  getWardrobe,
  listSkins,
  modelOf,
  resetSkin,
  restoreSkin,
  SKINS_KEY,
  textureOf,
  wardrobeKey,
  wearCape,
  wearSkin,
  type Cape,
  type Skin,
  type SkinModel,
  type Wardrobe,
} from '../lib/skins';
import { isTauri } from '../lib/tauri';
import { useAuth } from '../stores/auth';
import { notify } from '../stores/notices';

export function Skins() {
  const t = useT();
  const account = useAccount();
  return (
    <>
      <Header title={t('nav.skins')} />
      {!isTauri() ? (
        <p className="p-6 text-text-muted">{t('settings.desktopOnly')}</p>
      ) : account === undefined ? (
        <div className="p-6">
          <Waiting />
        </div>
      ) : (
        <Wardrobes key={account?.id ?? ''} account={account} />
      )}
    </>
  );
}

/** Was gerade angesehen wird; `null`: was das Konto trägt. */
type Shown = { skin: Skin } | { cape: Cape | null } | null;

function Wardrobes({ account }: { account: AccountSummary | null }) {
  const t = useT();
  const qc = useQueryClient();
  const errText = useGameErrorText();
  const { run } = useProfileActions();
  const openLogin = useAuth((s) => s.open);
  const id = account?.id ?? '';
  const skins = useQuery({ queryKey: SKINS_KEY, queryFn: listSkins });
  const wardrobe = useQuery({ queryKey: wardrobeKey(id), queryFn: () => getWardrobe(id), enabled: account !== null });
  const [shown, setShown] = useState<Shown>(null);
  const [behind, setBehind] = useState(false);
  const [query, setQuery] = useState('');
  const [renaming, setRenaming] = useState<Skin | null>(null);
  const refresh = () => qc.invalidateQueries({ queryKey: SKINS_KEY });

  // Bis Minecraft antwortet (oder ohne Netz) gilt, was der Launcher vom Konto weiß.
  const worn: Wardrobe = wardrobe.data ?? { skinUrl: account?.skinUrl ?? null, skinModel: account?.skinModel ?? 'classic', capes: [] };
  const wornCape = wardrobe.data ? (worn.capes.find((c) => c.worn)?.url ?? null) : (account?.capeUrl ?? null);
  const isWorn = (s: Skin) => s.texture !== undefined && s.texture === textureOf(worn.skinUrl) && s.model === worn.skinModel;
  const list = skins.data ?? [];
  const found = list.filter((s) => s.name.toLowerCase().includes(query.trim().toLowerCase()));
  const chosen = shown && 'skin' in shown ? (list.find((s) => s.id === shown.skin.id) ?? null) : null;
  const triesCape = shown !== null && 'cape' in shown;
  const look: Look = {
    ...(chosen ? { skin: skinPicture(chosen.id), model: chosen.model } : { skin: worn.skinUrl, model: worn.skinModel }),
    cape: triesCape ? (shown.cape?.url ?? null) : wornCape,
  };

  const change = useMutation({
    mutationFn: ({ work }: { text: string; work: () => Promise<Wardrobe> }) => work(),
    onSuccess: (now, { text }) => {
      qc.setQueryData(wardrobeKey(id), now);
      setShown(null);
      notify(text);
      void refresh();
    },
    onError: (e) => notify(errText(e), { bad: true }),
  });
  const wear = (s: Skin) => change.mutate({ text: t('skins.worn', { name: s.name }), work: () => wearSkin(id, s.id) });
  const put = (c: Cape | null) => change.mutate({ text: c ? t('capes.worn', { name: c.name }) : t('capes.off'), work: () => wearCape(id, c?.id ?? null) });

  const add = (paths: string[]) =>
    run(async () => {
      let last: Skin | null = null;
      for (const path of paths.filter((p) => p.toLowerCase().endsWith('.png'))) last = await addSkinFile(path, await modelOf(await readPicture(path)));
      await refresh();
      if (last) setShown({ skin: last });
    });
  const upload = () => run(async () => void (await add([(await pickFile({ filters: [{ name: 'Skin', extensions: ['png'] }] })) ?? []].flat())));
  const over = useFileDrop((paths) => void add(paths), renaming === null);

  const keepWorn = () =>
    run(async () => {
      const texture = textureOf(worn.skinUrl);
      if (!texture || !account) return;
      await addWornSkin(texture, account.name, worn.skinModel);
      await refresh();
      notify(t('skins.kept'));
    });
  const remove = (s: Skin) =>
    run(async () => {
      await deleteSkin(s.id);
      await refresh();
      notify(t('skins.removed', { name: s.name }), {
        undo: async () => {
          await restoreSkin(s);
          await refresh();
        },
      });
    });
  const setModel = (s: Skin, model: SkinModel) =>
    run(async () => {
      await changeSkin(s.id, { model });
      await refresh();
    });

  const title = chosen ? chosen.name : triesCape ? (shown.cape?.name ?? t('capes.none')) : t(account ? 'skins.now' : 'skins.preview');
  const kept = list.some((s) => s.texture !== undefined && s.texture === textureOf(worn.skinUrl));
  return (
    <section aria-label={t('nav.skins')} className="dbl-scroll relative grid min-h-0 flex-1 content-start gap-6 overflow-y-auto px-6 py-5 @[50rem]/main:grid-cols-[calc(276*var(--u))_1fr]">
      <div className="dbl-stage @[50rem]/main:sticky @[50rem]/main:top-0">
        <h2 className="dbl-px w-full truncate">{title}</h2>
        <Figure3D look={look} height={318} behind={behind} label={t('skins.figure', { name: title })} />
        <p className="text-xs text-text-muted">{t('skins.turnHint')}</p>
        <div className="flex w-full flex-wrap justify-center gap-1">
          <button type="button" aria-pressed={behind} onClick={() => setBehind(!behind)} className="dbl-btn dbl-btn--second dbl-btn--small">
            <Icon name="refresh" size={12} />
            {t(behind ? 'skins.front' : 'skins.behind')}
          </button>
          {!shown && account && !kept && textureOf(worn.skinUrl) && (
            <button type="button" onClick={() => void keepWorn()} className="dbl-btn dbl-btn--second dbl-btn--small">
              <Icon name="plus" size={12} />
              {t('skins.keep')}
            </button>
          )}
        </div>
        {chosen && <Choice label={t('skins.arms')} value={chosen.model} options={[{ id: 'classic', label: t('skins.classic') }, { id: 'slim', label: t('skins.slim') }]} onChange={(m) => void setModel(chosen, m)} />}
        {!account ? (
          <>
            <button type="button" onClick={openLogin} className="dbl-btn">
              {t('account.signIn')}
            </button>
            <p className="text-center text-xs text-text-muted">{t('skins.signInHint')}</p>
          </>
        ) : shown ? (
          <div className="flex flex-wrap justify-center gap-1">
            <button type="button" onClick={() => setShown(null)} className="dbl-btn dbl-btn--second">
              {t('ui.back')}
            </button>
            <button
              type="button"
              disabled={change.isPending || (chosen !== null && isWorn(chosen))}
              onClick={() => (chosen ? wear(chosen) : triesCape && put(shown.cape))}
              className="dbl-btn dbl-btn--glow"
            >
              <Icon name="check" size={12} />
              {t(chosen && isWorn(chosen) ? 'skins.isWorn' : 'skins.wear')}
            </button>
          </div>
        ) : (
          worn.skinUrl && (
            <button
              type="button"
              disabled={change.isPending}
              onClick={() => change.mutate({ text: t('skins.wasReset'), work: () => resetSkin(id) })}
              className="dbl-link text-xs text-text-muted"
            >
              {t('skins.reset')}
            </button>
          )
        )}
        {account && <p className="text-center text-xs text-text-muted">{t('skins.everywhere')}</p>}
      </div>

      <div className="grid grid-cols-1 min-w-0 content-start gap-7">
        <section aria-labelledby="skins-title">
          <div className="mb-3 flex flex-wrap items-center gap-2">
            <h2 id="skins-title" className="dbl-px mr-auto">
              {t('skins.collection')}
            </h2>
            {list.length > 5 && <SearchField label={t('skins.search')} value={query} onChange={setQuery} className="dbl-field--small w-52" />}
            <button type="button" onClick={() => void upload()} className="dbl-btn dbl-btn--big">
              <Icon name="import" size={13} />
              {t('skins.add')}
            </button>
          </div>
          {skins.error != null && <Alert>{errText(skins.error)}</Alert>}
          <ul className="dbl-cards">
            {found.map((s) => (
              <li key={s.id} className={`dbl-card ${chosen?.id === s.id || (!shown && isWorn(s)) ? 'dbl-card--on' : ''}`}>
                <button type="button" aria-pressed={chosen?.id === s.id} onClick={() => setShown({ skin: s })} className="dbl-card__main">
                  <FigureFlat look={{ skin: skinPicture(s.id), model: s.model }} height={128} />
                  <span className="w-full truncate text-center">{s.name}</span>
                  <small>{isWorn(s) ? t('skins.isWorn') : s.model === 'slim' ? t('skins.slim') : ' '}</small>
                </button>
                <div className="absolute top-1 right-1">
                  <Menu
                    small
                    label={t('content.menuOf', { name: s.name })}
                    items={[
                      { icon: 'pencil', label: t('skins.rename'), run: () => setRenaming(s) },
                      { icon: 'person', label: t(s.model === 'slim' ? 'skins.makeClassic' : 'skins.makeSlim'), run: () => void setModel(s, s.model === 'slim' ? 'classic' : 'slim') },
                      { icon: 'trash', label: t('instances.delete'), run: () => void remove(s), bad: true },
                    ]}
                  />
                </div>
              </li>
            ))}
            {query.trim() === '' && (
              <li>
                <button type="button" onClick={() => void upload()} className={`dbl-card dbl-card--new ${over ? 'dbl-drop--over' : ''}`}>
                  <Icon name="plus" size={22} />
                  <span>{t('skins.drop')}</span>
                </button>
              </li>
            )}
          </ul>
          {query.trim() !== '' && found.length === 0 && <p className="text-sm text-text-muted">{t('content.nothingHere')}</p>}
        </section>

        <section aria-labelledby="capes-title">
          <h2 id="capes-title" className="dbl-px mb-3">
            {t('capes.title')}
          </h2>
          {!account ? (
            <p className="text-sm text-text-muted">{t('capes.signIn')}</p>
          ) : wardrobe.isPending ? (
            <Waiting />
          ) : wardrobe.error ? (
            <div className="flex flex-wrap items-center gap-3">
              <Alert>{errText(wardrobe.error)}</Alert>
              <button type="button" onClick={() => void wardrobe.refetch()} className="dbl-btn dbl-btn--second dbl-btn--small">
                {t('login.retry')}
              </button>
            </div>
          ) : (
            <>
              <ul className="dbl-cards">
                {[null, ...worn.capes].map((c) => {
                  const on = c ? c.worn : !worn.capes.some((w) => w.worn);
                  const tried = triesCape && (shown.cape?.id ?? null) === (c?.id ?? null);
                  return (
                    <li key={c?.id ?? ''} className={`dbl-card ${tried || (on && !triesCape) ? 'dbl-card--on' : ''}`}>
                      <button
                        type="button"
                        aria-pressed={tried}
                        onClick={() => {
                          setShown({ cape: c });
                          setBehind(true);
                        }}
                        className="dbl-card__main dbl-card__main--cape"
                      >
                        {c ? <CapePicture src={c.url} height={80} /> : <span className="dbl-cape-none" aria-hidden="true" />}
                        <span className="w-full truncate text-center">{c?.name ?? t('capes.none')}</span>
                        <small>{on ? t('skins.isWorn') : ' '}</small>
                      </button>
                    </li>
                  );
                })}
              </ul>
              <p className="mt-3 flex items-center gap-2 text-xs text-text-muted">
                <Icon name="check" size={12} className="text-success" />
                {t('capes.hint')}
              </p>
            </>
          )}
        </section>
      </div>
      {renaming && <Rename skin={renaming} onClose={() => setRenaming(null)} onSaved={() => void refresh()} />}
    </section>
  );
}

function Rename({ skin, onClose, onSaved }: { skin: Skin; onClose: () => void; onSaved: () => void }) {
  const t = useT();
  const { run } = useProfileActions();
  const [name, setName] = useState(skin.name);
  return (
    <Dialog title={t('skins.rename')} onClose={onClose} width={420} sticky>
      <form
        className="grid grid-cols-1 gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          onClose();
          void run(async () => {
            await changeSkin(skin.id, { name });
            onSaved();
          });
        }}
      >
        <Labelled label={t('instances.name')}>{(id) => <input id={id} data-focus required maxLength={40} value={name} onChange={(e) => setName(e.target.value)} className="dbl-input" />}</Labelled>
        <div className="dbl-foot">
          <button type="button" onClick={onClose} className="dbl-btn dbl-btn--second">
            {t('versions.cancel')}
          </button>
          <button type="submit" disabled={!name.trim()} className="dbl-btn">
            {t('instanceSettings.save')}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
