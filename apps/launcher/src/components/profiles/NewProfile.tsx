// Neues Profil: Name, Bild, Loader, Versionen, Gruppe. Danach lädt der Launcher gleich, was es braucht.
import { useMutation, useQuery } from '@tanstack/react-query';
import { useId, useState } from 'react';
import { useT } from '../../i18n';
import { setProfilePicture } from '../../lib/content';
import { createInstance, LOADER_KINDS, LOADER_NAMES, type InstanceView, type LoaderKind } from '../../lib/game';
import { ownGroups } from '../../lib/profiles';
import { defaultLoaderVersion, listLoaderVersions, listVersions } from '../../lib/versions';
import { useListFilter } from '../../stores/listFilter';
import { useGameErrorText } from '../gameText';
import { Icon } from '../Icon';
import { builtinIcon } from '../Picture';
import { Alert, Choice, Dialog, Labelled, Select, Switch, Waiting } from '../ui';
import { GroupField } from './GroupField';
import { PicturePicker, type PictureChoice } from './PicturePicker';
import { useProfileActions } from './useProfiles';

type LoaderChoice = 'vanilla' | LoaderKind;
const FRESH = 10 * 60 * 1000;

/** Das Profil soll für etwas Bestimmtes sein: ein Vorschlag, was dazu passt, und was danach kommt. */
export interface Wished {
  loader?: LoaderKind;
  minecraft?: string;
  hint: string;
  onCreated: (inst: InstanceView) => void;
}

export function NewProfileDialog({ profiles, wished, onClose }: { profiles: InstanceView[]; wished?: Wished; onClose: () => void }) {
  const t = useT();
  const errText = useGameErrorText();
  const { arrived, run } = useProfileActions();
  const group0 = useListFilter((s) => (s.group.startsWith('own:') ? s.group.slice('own:'.length) : ''));
  const [name, setName] = useState('');
  const [picture, setPicture] = useState<PictureChoice>({ kind: 'builtin', name: 'block' });
  const [loader, setLoader] = useState<LoaderChoice>(wished ? (wished.loader ?? 'vanilla') : 'fabric');
  const [pack, setPack] = useState(true);
  const packId = useId();
  const [version, setVersion] = useState(wished?.minecraft ?? '');
  const [loaderVersion, setLoaderVersion] = useState('');
  const [snapshots, setSnapshots] = useState(false);
  const [group, setGroup] = useState(group0);
  const snapshotsId = useId();

  const versions = useQuery({ queryKey: ['versions', snapshots, false], queryFn: () => listVersions(snapshots, false), staleTime: FRESH });
  const list = versions.data?.versions ?? [];
  const chosen = list.some((v) => v.id === version) ? version : (versions.data?.latestRelease ?? '');
  const withLoader = loader !== 'vanilla';
  const loaderVersions = useQuery({
    queryKey: ['loaderVersions', loader, chosen],
    queryFn: () => listLoaderVersions(loader as LoaderKind, chosen),
    enabled: withLoader && chosen !== '',
    staleTime: FRESH,
  });
  const loaderList = withLoader ? (loaderVersions.data ?? []) : [];
  const best = defaultLoaderVersion(loaderList);
  const chosenLoader = loaderList.some((v) => v.version === loaderVersion) ? loaderVersion : best;
  const ready = chosen !== '' && (!withLoader || chosenLoader !== '');
  // Das Profil für etwas Bestimmtes lädt gleich danach selbst.
  const offersPack = !wished && loader === 'fabric';
  const loaderName = LOADER_NAMES[loader] ?? 'Minecraft';
  const defaultName = chosen && `${loaderName} ${chosen}`;

  const create = useMutation({
    mutationFn: async () => {
      const icon = picture.kind === 'builtin' ? builtinIcon(picture.name) : undefined;
      const inst = await createInstance(name.trim() || defaultName, chosen, withLoader ? { kind: loader, version: chosenLoader } : undefined, {
        icon,
        group: group.trim() || undefined,
      });
      // Das Profil gibt es jetzt. Scheitert nur sein Bild, bleibt es trotzdem.
      if (picture.kind === 'own') await run(() => setProfilePicture(inst.id, picture.data));
      return inst;
    },
    onSuccess: (inst) => {
      onClose();
      if (wished) wished.onCreated(inst);
      else void arrived(inst, offersPack && pack);
    },
  });

  return (
    <Dialog title={t('profiles.new')} onClose={onClose} busy={create.isPending} sticky>
      <form
        aria-label={t('profiles.new')}
        className="grid grid-cols-1 gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (ready) create.mutate();
        }}
      >
        <Labelled label={t('instances.name')}>
          {(id) => <input id={id} data-focus value={name} maxLength={64} placeholder={defaultName} onChange={(e) => setName(e.target.value)} className="dbl-input" />}
        </Labelled>
        <div className="dbl-label">
          <span>{t('picture.title')}</span>
          <PicturePicker value={picture} onChange={setPicture} />
        </div>
        <div className="dbl-label">
          <span>{t('profiles.loader')}</span>
          <Choice
            label={t('profiles.loader')}
            value={loader}
            options={[{ id: 'vanilla' as LoaderChoice, label: 'Vanilla' }, ...LOADER_KINDS.map((id) => ({ id, label: LOADER_NAMES[id] ?? id }))]}
            // Fabric und Quilt haben gleiche Nummern: Ein anderer Loader beginnt bei seiner neuesten fertigen.
            onChange={(id) => {
              setLoader(id);
              setLoaderVersion('');
            }}
          />
        </div>
        <div className="grid gap-4 sm:grid-cols-2">
          <Labelled
            label={t('profiles.minecraft')}
            hint={
              <span className="flex items-center gap-2">
                <input id={snapshotsId} type="checkbox" checked={snapshots} onChange={(e) => setSnapshots(e.target.checked)} />
                <label htmlFor={snapshotsId}>{t('versions.snapshots')}</label>
              </span>
            }
          >
            {(id) => (
              <Select id={id} value={chosen} disabled={!versions.data} onChange={(e) => setVersion(e.target.value)}>
                {list.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.id}
                  </option>
                ))}
              </Select>
            )}
          </Labelled>
          {withLoader && (
            <Labelled label={t('profiles.loaderVersion', { loader: loaderName })}>
              {(id) => (
                <Select id={id} value={chosenLoader} disabled={loaderList.length === 0} onChange={(e) => setLoaderVersion(e.target.value)}>
                  {loaderList.length === 0 && <option value="">{loaderVersions.isLoading ? t('ui.loading') : '–'}</option>}
                  {loaderList.map((v) => (
                    <option key={v.version} value={v.version}>
                      {v.stable && v.version === best ? `${v.version} (${t('profiles.recommended')})` : v.stable ? v.version : `${v.version} (${t('instances.loaderBeta')})`}
                    </option>
                  ))}
                </Select>
              )}
            </Labelled>
          )}
        </div>
        {offersPack && (
          <div className="dbl-row flex items-center gap-4 px-4 py-3">
            <label htmlFor={packId} className="min-w-0 flex-1 cursor-pointer">
              <span className="dbl-px block">{t('pack.title')}</span>
              <span className="text-xs text-text-muted">{t('pack.text')}</span>
            </label>
            <Switch id={packId} label={t('pack.with')} checked={pack} onChange={setPack} />
          </div>
        )}
        <GroupField value={group} onChange={setGroup} groups={ownGroups(profiles).map((g) => g.name)} />
        {/* Ist der Knopf aus, steht hier, warum. */}
        {!versions.data && versions.isFetching && <Waiting>{t('versions.loading')}</Waiting>}
        {!versions.data && !versions.isFetching && versions.error != null && (
          <Alert>
            {errText(versions.error)}{' '}
            <button type="button" onClick={() => void versions.refetch()} className="underline">
              {t('login.retry')}
            </button>
          </Alert>
        )}
        {withLoader && loaderVersions.isSuccess && loaderList.length === 0 && <p className="text-sm text-warning">{t('instances.loaderMissing', { loader: loaderName, version: chosen })}</p>}
        {withLoader && loaderVersions.error != null && <Alert>{errText(loaderVersions.error)}</Alert>}
        {create.error != null && <Alert>{errText(create.error)}</Alert>}
        <p className="text-sm text-text-muted">{wished?.hint ?? t('profiles.newHint')}</p>
        <div className="dbl-foot">
          <button type="button" disabled={create.isPending} onClick={onClose} className="dbl-btn dbl-btn--second">
            {t('versions.cancel')}
          </button>
          <button type="submit" disabled={!ready || create.isPending} className="dbl-btn dbl-btn--big">
            <Icon name="plus" size={12} />
            {t(create.isPending ? 'instances.creating' : 'instances.create')}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
