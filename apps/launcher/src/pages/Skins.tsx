// Skins: links die Figur in 3D, rechts die eigene Sammlung. Was hier angezogen wird, gilt für das
// Minecraft-Konto, also auf jedem Server.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { open as pickFile } from '@tauri-apps/plugin-dialog';
import { useState } from 'react';
import { Figure3D, FigureFlat, type Look } from '../components/Figure';
import { useGameErrorText } from '../components/gameText';
import { Icon } from '../components/Icon';
import { useProfileActions } from '../components/profiles/useProfiles';
import { Alert, Choice, Menu, SearchField } from '../components/ui';
import { useFileDrop } from '../components/useFileDrop';
import { RenameDialog } from '../components/wardrobe/RenameDialog';
import { useSeenCape, useWardrobe } from '../components/wardrobe/useWardrobe';
import { WardrobePage } from '../components/wardrobe/WardrobePage';
import { useT } from '../i18n';
import type { AccountSummary } from '../lib/accounts';
import { readPicture } from '../lib/content';
import { skinPicture } from '../lib/pictures';
import { addSkinFile, addWornSkin, changeSkin, deleteSkin, listSkins, modelOf, resetSkin, restoreSkin, SKINS_KEY, textureOf, wardrobeKey, wearSkin, type Skin, type SkinModel, type Wardrobe } from '../lib/skins';
import { useAuth } from '../stores/auth';
import { useNav } from '../stores/navigation';
import { notify } from '../stores/notices';

export function Skins() {
  return <WardrobePage title={useT()('nav.skins')} Content={Collection} />;
}

function Collection({ account }: { account: AccountSummary | null }) {
  const t = useT();
  const qc = useQueryClient();
  const errText = useGameErrorText();
  const { run } = useProfileActions();
  const openLogin = useAuth((s) => s.open);
  const id = account?.id ?? '';
  const skins = useQuery({ queryKey: SKINS_KEY, queryFn: listSkins });
  const { worn, cape } = useWardrobe(account);
  const seenCape = useSeenCape(cape);
  const go = useNav((s) => s.go);
  // Was gerade angesehen wird; `null`: was das Konto trägt.
  const [shown, setShown] = useState<string | null>(null);
  const [behind, setBehind] = useState(false);
  const [query, setQuery] = useState('');
  const [renaming, setRenaming] = useState<Skin | null>(null);
  const refresh = () => qc.invalidateQueries({ queryKey: SKINS_KEY });

  const isWorn = (s: Skin) => s.texture !== undefined && s.texture === textureOf(worn.skinUrl) && s.model === worn.skinModel;
  const list = skins.data ?? [];
  const found = list.filter((s) => s.name.toLowerCase().includes(query.trim().toLowerCase()));
  const chosen = list.find((s) => s.id === shown) ?? null;
  const look: Look = { ...(chosen ? { skin: skinPicture(chosen.id), model: chosen.model } : { skin: worn.skinUrl, model: worn.skinModel }), cape: seenCape };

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

  const add = (paths: string[]) =>
    run(async () => {
      let last: Skin | null = null;
      for (const path of paths.filter((p) => p.toLowerCase().endsWith('.png'))) last = await addSkinFile(path, await modelOf(await readPicture(path)));
      await refresh();
      if (last) setShown(last.id);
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

  const title = chosen?.name ?? t(account ? 'skins.now' : 'skins.preview');
  const kept = list.some((s) => s.texture !== undefined && s.texture === textureOf(worn.skinUrl));
  return (
    <>
      <div className="dbl-stage @[50rem]/main:sticky @[50rem]/main:top-0">
        <h2 className="dbl-px w-full truncate">{title}</h2>
        <Figure3D look={look} height={318} behind={behind} label={t('skins.figure', { name: title })} gestures />
        <p className="text-xs text-text-muted">{t('skins.turnHint')}</p>
        <div className="flex w-full flex-wrap justify-center gap-1">
          <button type="button" aria-pressed={behind} onClick={() => setBehind(!behind)} className="dbl-btn dbl-btn--second dbl-btn--small">
            <Icon name="refresh" size={12} />
            {t(behind ? 'skins.front' : 'skins.behind')}
          </button>
          {!chosen && account && !kept && textureOf(worn.skinUrl) && (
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
        ) : chosen ? (
          <div className="flex flex-wrap justify-center gap-1">
            <button type="button" onClick={() => setShown(null)} className="dbl-btn dbl-btn--second">
              {t('ui.back')}
            </button>
            <button
              type="button"
              disabled={change.isPending || isWorn(chosen)}
              onClick={() => wear(chosen)}
              className="dbl-btn dbl-btn--glow"
            >
              <Icon name="check" size={12} />
              {t(isWorn(chosen) ? 'skins.isWorn' : 'skins.wear')}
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
        <button type="button" onClick={() => go('capes')} className="dbl-link flex items-center gap-2 text-xs text-text-muted">
          <Icon name="cape" size={12} />
          {t('skins.toCapes')}
        </button>
      </div>

      <section aria-labelledby="skins-title" className="min-w-0">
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
              <li key={s.id} className={`dbl-card ${chosen?.id === s.id || (!chosen && isWorn(s)) ? 'dbl-card--on' : ''}`}>
                <button type="button" aria-pressed={chosen?.id === s.id} onClick={() => setShown(s.id)} className="dbl-card__main">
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
      {renaming && (
        <RenameDialog
          name={renaming.name}
          onClose={() => setRenaming(null)}
          onSave={(name) =>
            void run(async () => {
              await changeSkin(renaming.id, { name });
              await refresh();
            })
          }
        />
      )}
    </>
  );
}
