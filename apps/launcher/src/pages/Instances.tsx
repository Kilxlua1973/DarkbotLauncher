// Instances: list, create, play, live log. The version installer stays below for repairs.
import { GameLog } from '../components/GameLog';
import { InstanceList } from '../components/InstanceList';
import { VersionInstaller } from '../components/VersionInstaller';
import { useT } from '../i18n';

export function Instances() {
  const t = useT();
  return (
    <section className="relative flex h-full flex-col gap-6 overflow-auto p-10">
      <h1 className="font-pixel text-3xl text-text">{t('nav.instances')}</h1>
      <InstanceList />
      <GameLog />
      <VersionInstaller />
    </section>
  );
}
