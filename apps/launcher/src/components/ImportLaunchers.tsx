// Instances from other launchers: search, choose, copy. The originals stay as they are.
import { useQuery } from '@tanstack/react-query';
import { open } from '@tauri-apps/plugin-dialog';
import { useState } from 'react';
import { useT } from '../i18n';
import { canStart, LOADER_NAMES, type InstanceView } from '../lib/game';
import { LAUNCHER_NAMES, scanImports, type FoundInstance, type ImportProgress, type ImportResult, type LauncherId } from '../lib/importer';
import { formatBytes } from '../lib/storage';
import { useImporter } from '../stores/importer';
import { useGameErrorText } from './gameText';

function Progress({ progress }: { progress: ImportProgress | null }) {
  const t = useT();
  const cancel = useImporter((s) => s.cancel);
  const copying = progress?.phase === 'copying' ? progress : null;
  const percent = copying && copying.totalBytes > 0 ? Math.min(100, Math.floor((copying.doneBytes / copying.totalBytes) * 100)) : 0;
  return (
    <div className="flex flex-col gap-1">
      <div
        className="h-3 overflow-hidden rounded bg-bg"
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent}
        aria-label={t('import.progress')}
      >
        <div className="h-full bg-accent transition-[width]" style={{ width: `${percent}%` }} />
      </div>
      {/* Read aloud only when the next instance begins, not with every number. */}
      <p role="status" className="text-xs text-text-muted">
        {copying
          ? t('import.copying', { index: copying.index, count: copying.count, name: copying.name })
          : t('import.counting', { name: progress?.name ?? '' })}
      </p>
      {copying && (
        <p className="text-xs text-text-muted">
          {t('import.copied', { done: formatBytes(copying.doneBytes), total: formatBytes(copying.totalBytes) })}
        </p>
      )}
      <p className="text-xs text-text-muted">
        {t('import.keepOpen')}{' '}
        <button type="button" onClick={cancel} className="underline">
          {t('versions.cancel')}
        </button>
      </p>
    </div>
  );
}

function Result({ result }: { result: ImportResult }) {
  const t = useT();
  const errText = useGameErrorText();
  const linked = result.imported.filter((i) => i.links.length > 0);
  return (
    <div role="status" className="flex flex-col gap-1 text-sm">
      {result.imported.length > 0 && (
        <p className="text-success">{t('import.done', { count: result.imported.length, names: result.imported.map((i) => i.name).join(', ') })}</p>
      )}
      {linked.map((i, n) => (
        <p key={n} className="text-text">
          {t('import.links', { name: i.name, links: i.links.join(', ') })}
        </p>
      ))}
      {result.failed.map((f, n) => (
        <p key={n} className="text-danger">
          {t('import.failed', { name: f.name, reason: errText({ code: f.code, message: f.code }) })}
          {f.path && ` (${f.path})`}
        </p>
      ))}
      {result.noSpace && (
        <p className="text-danger">
          {t('import.noSpace', { needed: formatBytes(result.noSpace.needed), free: formatBytes(result.noSpace.free) })}
        </p>
      )}
      {result.cancelled && <p className="text-text-muted">{t('import.cancelled')}</p>}
    </div>
  );
}

function byLauncher(found: FoundInstance[]): [LauncherId, FoundInstance[]][] {
  const groups = new Map<LauncherId, FoundInstance[]>();
  for (const f of found) groups.set(f.launcher, [...(groups.get(f.launcher) ?? []), f]);
  return [...groups];
}

export function ImportLaunchers({ instances }: { instances: InstanceView[] }) {
  const t = useT();
  const imp = useImporter();
  const errText = useGameErrorText();
  const [folder, setFolder] = useState<string | null>(null);
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  // Searched anew every time this opens; the other launchers change in between.
  const scan = useQuery({ queryKey: ['import-scan', folder], queryFn: () => scanImports(folder), gcTime: 0, staleTime: Infinity, retry: false });
  const { found, problems } = scan.data ?? { found: [], problems: [] };
  const there = (f: FoundInstance) => instances.some((i) => i.name === f.name && i.minecraft === f.minecraft && i.loader === f.loader);

  const search = (dir: string | null) => {
    setChosen(new Set());
    if (dir === folder) void scan.refetch();
    else setFolder(dir);
  };
  const pick = async () => {
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir === 'string') search(dir);
  };
  const toggle = (id: string) => {
    const next = new Set(chosen);
    if (!next.delete(id)) next.add(id);
    setChosen(next);
  };

  return (
    <section className="flex flex-col gap-3 rounded-dbl border border-border bg-bg p-4" aria-label={t('import.title')}>
      <h3 className="font-semibold text-text">{t('import.title')}</h3>
      <p className="text-sm text-text-muted">{t('import.intro')}</p>
      {imp.running ? (
        <Progress progress={imp.progress} />
      ) : (
        <>
          {imp.result && <Result result={imp.result} />}
          {(imp.error ?? scan.error) != null && (
            <p role="alert" className="text-sm text-danger">
              {errText(imp.error ?? scan.error)}
            </p>
          )}
          {scan.isFetching && <p className="text-sm text-text-muted">{t('import.searching')}</p>}
          {folder && <p className="text-xs text-text-muted">{t('import.inFolder', { folder })}</p>}
          {scan.data && !scan.isFetching && found.length === 0 && (
            <p className="text-sm text-text">{t(folder ? 'import.nothingInFolder' : 'import.nothing')}</p>
          )}
          {byLauncher(found).map(([launcher, list]) => (
            <fieldset key={launcher} className="flex flex-col gap-2">
              <legend className="mb-1 text-sm font-semibold text-text-muted">{LAUNCHER_NAMES[launcher]}</legend>
              {list.map((f) => (
                <label key={f.id} title={f.folder} className="flex items-start gap-2 text-sm text-text">
                  <input type="checkbox" checked={chosen.has(f.id)} onChange={() => toggle(f.id)} className="mt-1" />
                  <span>
                    {f.name}
                    <span className="block text-xs text-text-muted">
                      {[
                        f.minecraft,
                        ...(f.loader === 'vanilla' ? [] : [LOADER_NAMES[f.loader] ?? f.loader]),
                        ...(there(f) ? [t('import.there')] : []),
                        ...f.hints.map((h) => t(`import.hint.${h}`)),
                      ].join(' · ')}
                    </span>
                  </span>
                </label>
              ))}
            </fieldset>
          ))}
          {found.some((f) => !canStart(f)) && <p className="text-xs text-text-muted">{t('import.loaderNote')}</p>}
          {problems.length > 0 && (
            <div className="text-xs text-text-muted">
              <p>{t('import.problems')}</p>
              <ul className="list-disc pl-5">
                {problems.map((p, n) => (
                  <li key={n}>
                    {[LAUNCHER_NAMES[p.launcher], p.name].filter(Boolean).join(' · ')}: {t(`import.why.${p.why}`)}
                  </li>
                ))}
              </ul>
            </div>
          )}
          <div className="flex flex-wrap items-center gap-3">
            {found.length > 0 && (
              <>
                <button
                  type="button"
                  disabled={chosen.size === 0}
                  onClick={() => {
                    void imp.start(found.filter((f) => chosen.has(f.id)).map((f) => f.id));
                    setChosen(new Set());
                  }}
                  className="rounded-dbl bg-primary px-4 py-2 text-primary-text hover:bg-primary-hover disabled:cursor-not-allowed disabled:opacity-50"
                >
                  {t('import.start', { count: chosen.size })}
                </button>
                <button
                  type="button"
                  onClick={() => setChosen(new Set(chosen.size > 0 ? [] : found.filter((f) => !there(f)).map((f) => f.id)))}
                  className="text-sm text-text-muted underline"
                >
                  {t(chosen.size > 0 ? 'import.none' : 'import.all')}
                </button>
              </>
            )}
            <button type="button" onClick={() => void pick()} className="text-sm text-text-muted underline">
              {t('import.pick')}
            </button>
            <button type="button" disabled={scan.isFetching} onClick={() => search(null)} className="text-sm text-text-muted underline">
              {t('import.again')}
            </button>
          </div>
        </>
      )}
    </section>
  );
}
