// Rahmen für „Skins“ und „Capes“: links die Figur, rechts die Sammlung. Mit einem anderen Konto
// fängt die Seite von vorn an.
import type { ComponentType } from 'react';
import { useT } from '../../i18n';
import type { AccountSummary } from '../../lib/accounts';
import { isTauri } from '../../lib/tauri';
import { Header } from '../Header';
import { Waiting } from '../ui';
import { useAccount } from '../useAccount';

export function WardrobePage({ title, Content }: { title: string; Content: ComponentType<{ account: AccountSummary | null }> }) {
  const t = useT();
  const account = useAccount();
  return (
    <>
      <Header title={title} />
      {!isTauri() ? (
        <p className="p-6 text-text-muted">{t('settings.desktopOnly')}</p>
      ) : account === undefined ? (
        <div className="p-6">
          <Waiting />
        </div>
      ) : (
        <section aria-label={title} className="dbl-scroll relative grid min-h-0 flex-1 grid-cols-1 content-start gap-6 overflow-y-auto px-6 py-5 @[50rem]/main:grid-cols-[calc(276*var(--u))_1fr]">
          <Content key={account?.id ?? ''} account={account} />
        </section>
      )}
    </>
  );
}
