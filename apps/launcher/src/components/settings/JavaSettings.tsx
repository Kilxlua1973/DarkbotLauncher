// Settings section "Java": what the launcher installed, what is on this computer, and a
// path check. Saving a custom path per instance comes with the instance module.
import { useMutation, useQuery } from '@tanstack/react-query';
import { useId, useState } from 'react';
import { useT } from '../../i18n';
import { errorMessage } from '../../lib/accounts';
import { javaErrorKey, listJava, probeJava } from '../../lib/java';
import { isTauri } from '../../lib/tauri';
import { PanelButton, Section } from './parts';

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
      <Section id="java">
        <p className="py-4 text-sm text-text-muted">{t('java.desktopOnly')}</p>
      </Section>
    );
  }

  const installed = list.data?.installed ?? [];
  const detected = list.data?.detected ?? [];

  return (
    <Section id="java">
      <div className="flex flex-col gap-4 py-4">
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
              <h3 className="mb-1 text-base text-text">{t('java.installed')}</h3>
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
              <h3 className="mb-1 text-base text-text">{t('java.detected')}</h3>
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
          <PanelButton onClick={() => void list.refetch()} disabled={list.isFetching}>
            {t('java.rescan')}
          </PanelButton>
        </div>

        <form
          className="flex flex-wrap items-center gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            if (path.trim()) check.mutate(path.trim());
          }}
        >
          <label htmlFor={inputId} className="w-full text-base text-text">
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
            className="min-h-11 min-w-0 flex-[1_1_16rem] border border-border bg-bg px-3 text-text"
          />
          <PanelButton type="submit" disabled={!path.trim() || check.isPending}>
            {t('java.checkButton')}
          </PanelButton>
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
        <p className="text-sm text-text-muted">{t('java.hint')}</p>
      </div>
    </Section>
  );
}
