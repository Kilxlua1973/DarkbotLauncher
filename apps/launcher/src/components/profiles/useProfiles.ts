// Alles, was man mit einem Profil tun kann, an einer Stelle: Liste, Profilseite und Einstellungen
// benutzen dieselben Befehle mit denselben Meldungen.
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { save } from '@tauri-apps/plugin-dialog';
import { useT } from '../../i18n';
import { canStart, createInstance, deleteInstance, INSTANCES_KEY, listInstances, restoreInstance, type InstanceView } from '../../lib/game';
import { nameLinks } from '../../lib/importer';
import { createShortcut, duplicateInstance, exportInstance, importInstance, openInstanceFolder, updateInstance, type Instance } from '../../lib/instance';
import { importPack, installPack, isPack, PACK } from '../../lib/content';
import { DARKCRAFT, isDarkCraft } from '../../lib/profiles';
import { isTauri } from '../../lib/tauri';
import { defaultLoaderVersion, listLoaderVersions } from '../../lib/versions';
import { useDownloads } from '../../stores/downloads';
import { notify, whileBusy } from '../../stores/notices';
import { useGame } from '../../stores/game';
import { useNav } from '../../stores/navigation';
import { usePlayer } from '../../stores/player';
import { useInstall } from '../content/useInstall';
import { useGameErrorText } from '../gameText';

export const useProfiles = () => useQuery({ queryKey: INSTANCES_KEY, queryFn: listInstances, enabled: isTauri() });

type Named = Pick<InstanceView, 'id' | 'name'>;

export function useProfileActions() {
  const t = useT();
  const qc = useQueryClient();
  const errText = useGameErrorText();
  const { install } = useInstall();
  const reload = () => qc.invalidateQueries({ queryKey: INSTANCES_KEY });

  /** Führt etwas aus. Geht es schief, steht der Grund in einer Meldung. */
  const run = async (what: () => Promise<unknown>): Promise<boolean> => {
    try {
      await what();
      return true;
    } catch (e) {
      notify(errText(e), { bad: true });
      return false;
    }
  };
  /** Ein neues Profil ist da: zeigen und gleich laden, was es zum Spielen braucht, auf Wunsch mit dem DarkBot-Paket. */
  const arrived = async (inst: InstanceView, withPack = false) => {
    await reload();
    useGame.setState({ reveal: inst.id });
    useNav.getState().go('instances');
    if (withPack) {
      const wanted = Object.values(PACK).map((project) => ({ project }));
      // Abgebrochen, ohne Internet oder ein anderer Download läuft: Das Profil bleibt, nur die Mods fehlen noch.
      if (!(await install({ id: inst.id, kind: 'mod', world: null }, t('pack.title'), wanted, true))) return notify(t('pack.later', { name: inst.name }), { bad: true });
    }
    // Läuft schon ein anderer Download, holt „Spielen“ das später nach.
    if (canStart(inst)) void useDownloads.getState().startInstance(inst.id, inst.name);
  };
  /** Ein Modpack lädt lange: mit Fortschritt und „Abbrechen“ wie jeder Download. */
  const pack = async (label: string, load: () => Promise<InstanceView>) => {
    const inst = await useDownloads.getState().work(label, load);
    if (!inst) return;
    notify(t('profiles.imported', { name: inst.name }));
    await arrived(inst);
  };
  const links = (name: string, left: string[]) => left.length > 0 && notify(t('import.links', { name, links: nameLinks(left) }), { bad: true });

  return {
    reload,
    run,
    change: (id: string, patch: Partial<Instance>) =>
      run(async () => {
        const inst = await updateInstance(id, patch);
        qc.setQueryData(['instance', id], inst);
        await reload();
      }),
    /** In den Papierkorb, mit „Rückgängig“. */
    remove: ({ id, name }: Named) =>
      run(async () => {
        const key = await deleteInstance(id);
        const dl = useDownloads.getState();
        if (dl.running && dl.instance === id) dl.cancel();
        await reload();
        notify(t('profile.trashed', { name }), {
          undo: async () => {
            await restoreInstance(key);
            await reload();
          },
        });
      }),
    copy: (inst: Named & { linked?: boolean }) =>
      run(async () => {
        const copy = await whileBusy(t('profile.copying', { name: inst.name }), () => duplicateInstance(inst.id));
        await reload();
        notify(t('profile.copied', { name: copy.name }));
        if (inst.linked) notify(t('instanceSettings.duplicatedLinked'), { bad: true });
        links(copy.name, copy.links);
      }),
    exportZip: ({ id, name }: Named) =>
      run(async () => {
        const file = name.replace(/[^\p{L}\p{N} _-]/gu, '_').trim() || 'profil';
        const path = await save({ defaultPath: `${file}.zip`, filters: [{ name: 'Zip', extensions: ['zip'] }] });
        if (!path) return;
        const zip = await whileBusy(t('profile.exporting', { name }), () => exportInstance(id, path));
        notify(t('instanceSettings.exported', { path: zip.path }));
        links(name, zip.links);
      }),
    /** Ein Modpack (.mrpack) oder ein hier exportiertes Profil (.zip) von diesem Computer. */
    importFile: (path: string) =>
      run(async () => {
        const file = path.split(/[\\/]/).pop() ?? path;
        if (await isPack(path)) return pack(file, () => importPack(path));
        const inst = await whileBusy(t('profiles.importingFile', { file }), () => importInstance(path));
        notify(t('profiles.imported', { name: inst.name }));
        await arrived(inst);
      }),
    installPack: (title: string, project: string, version: string | null) => run(() => pack(title, () => installPack(project, version))),
    arrived,
    openFolder: ({ id }: Named) => run(() => openInstanceFolder(id)),
    shortcut: ({ id }: Named) => run(async () => notify(t('instanceSettings.shortcutDone', { path: await createShortcut(id) }))),
  };
}

/** Das fertige Profil für unseren Server: Es gibt es schon, oder ein Klick legt es an. */
export function useDarkCraft() {
  const list = useProfiles();
  const { reload, run } = useProfileActions();
  const profile = list.data?.instances.find(isDarkCraft) ?? null;
  const start = () =>
    run(async () => {
      let inst: Named | null = profile;
      if (!inst) {
        const { name, minecraft, address } = DARKCRAFT;
        const version = defaultLoaderVersion(await listLoaderVersions('fabric', minecraft));
        inst = await createInstance(name, minecraft, version ? { kind: 'fabric', version } : undefined, { icon: 'builtin:darkcraft', server: address });
        await reload();
      }
      void usePlayer.getState().play(inst);
    });
  return { profile, ready: list.data !== undefined, start };
}
