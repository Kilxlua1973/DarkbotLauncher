// Settings section "Java": what the launcher installed, what is on this computer, and a
// path check. Saving a custom path per instance comes with the instance module.
import { useMutation, useQuery } from '@tanstack/react-query';
import { useId, useState } from 'react';
import { useT } from '../i18n';
import { errorMessage } from '../lib/accounts';
import { javaErrorKey, listJava, probeJava } from '../lib/java';
import { isTauri } from '../lib/tauri';

export function JavaSettings() {
  const t = useT();
  const inputId = useId();
  const [path, setPath] = useState('');
  const list = useQuery({ queryKey: ['java'], queryFn: listJava, staleTime: 5 * 60 * 1000, enabled: isTauri() });
  const check = useMutation({ mutationFn: (p: string) => probeJava(p) });
  const errText = (e: unknown) => {
    const key = javaErrorKey(e);
    return key ? t(key) : errorMessage(e);
  };

  if (!isTauri()) {
    return (
      <section className="rounded-dbl border border-border bg-surface p-6" aria-label={t('java.title')}>
        <h2 className="font-pixel mb-2 text-lg text-text">{t('java.title')}</h2>
        <p className="text-text-muted">{t('java.desktopOnly')}</p>
      </section>
    );
  }

  const installed = list.data?.installed ?? [];
  const detected = list.data?.detected ?? [];

  return (
    <section className="flex flex-col gap-4 rounded-dbl border border-border bg-surface p-6" aria-label={t('java.title')}>
      <h2 className="font-pixel text-lg text-text">{t('java.title')}</h2>
      <p className="text-sm text-text-muted">{t('java.intro')}</p>

      {list.isLoading && (
        <p role="status" className="text-sm text-text-muted">
          {t('java.loading')}
        </p>
      )}
      {list.error && (
        <p role="alert" className="text-sm text-danger">
          {errText(list.error)}
        </p>
      )}

      {list.data && (
        <>
          <div>
            <h3 className="mb-1 text-sm font-semibold text-text">{t('java.installed')}</h3>
            {installed.length === 0 ? (
              <p className="text-sm text-text-muted">{t('java.none')}</p>
            ) : (
              <ul className="flex flex-col gap-1 text-sm text-text">
                {installed.map((j) => (
                  <li key={j.path}>
                    Java {j.major} · {j.version} · {t(`java.source.${j.source}`)}
                    <span className="block truncate text-xs text-text-muted" title={j.path}>
                      {j.path}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </div>
          <div>
            <h3 className="mb-1 text-sm font-semibold text-text">{t('java.detected')}</h3>
            {detected.length === 0 ? (
              <p className="text-sm text-text-muted">{t('java.noneDetected')}</p>
            ) : (
              <ul className="flex flex-col gap-1 text-sm text-text">
                {detected.map((j) => (
                  <li key={j.path}>
                    Java {j.major} · {j.version} · {j.vendor || '?'}
                    <span className="block truncate text-xs text-text-muted" title={j.path}>
                      {j.path}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </>
      )}
      <div>
        <button
          type="button"
          onClick={() => void list.refetch()}
          disabled={list.isFetching}
          className="text-sm text-text-muted underline disabled:opacity-50"
        >
          {t('java.rescan')}
        </button>
      </div>

      <form
        className="flex flex-wrap items-center gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          if (path.trim()) check.mutate(path.trim());
        }}
      >
        <label htmlFor={inputId} className="text-sm text-text">
          {t('java.check')}
        </label>
        <input
          id={inputId}
          value={path}
          onChange={(e) => {
            setPath(e.target.value);
            check.reset();
          }}
          placeholder={t('java.checkPlaceholder')}
          spellCheck={false}
          className="min-w-64 flex-1 rounded-dbl border border-border bg-bg px-3 py-2 text-text"
        />
        <button
          type="submit"
          disabled={!path.trim() || check.isPending}
          className="rounded-dbl bg-primary px-4 py-2 text-primary-text hover:bg-primary-hover disabled:cursor-not-allowed disabled:opacity-50"
        >
          {t('java.checkButton')}
        </button>
      </form>
      {check.data && (
        <p role="status" className="text-sm text-success">
          {t('java.checkOk', { major: check.data.major, vendor: check.data.vendor || '?', arch: check.data.arch || '?' })}
        </p>
      )}
      {check.error && (
        <p role="alert" className="text-sm text-danger">
          {errText(check.error)}
        </p>
      )}
      <p className="text-xs text-text-muted">{t('java.hint')}</p>
    </section>
  );
}
