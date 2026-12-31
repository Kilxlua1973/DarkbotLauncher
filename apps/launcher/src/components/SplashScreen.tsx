// Ladebildschirm: animiertes Logo und Schriftzug.
import { useT } from '../i18n';
import { Logo } from './Logo';

export function SplashScreen({ leaving = false }: { leaving?: boolean }) {
  const t = useT();
  return (
    <div
      className={`dbl-splash fixed inset-0 z-50 flex flex-col items-center justify-center gap-6 ${leaving ? 'dbl-splash--leaving' : ''}`}
      role="status"
      aria-live="polite"
    >
      <Logo size={128} animated />
      <h1 className="dbl-px dbl-px-48 text-[#F5F1F2]">
        DARKBOT <span className="text-[#FF2D46]">LAUNCHER</span>
      </h1>
      <p className="dbl-splash__dots dbl-px text-[#ADA2A5]">{t('app.loading')}</p>
    </div>
  );
}
