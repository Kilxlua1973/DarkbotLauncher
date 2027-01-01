import { render, screen } from '@testing-library/react';
import { beforeEach, expect, it } from 'vitest';
import { defaultLoaderVersion, type DownloadProgress } from '../lib/versions';
import { useDownloads } from '../stores/downloads';
import { resetStores } from '../test/profiles';
import { DownloadStatus } from './DownloadStatus';

beforeEach(resetStores);

const progress = (p: Partial<DownloadProgress>): DownloadProgress => ({
  totalFiles: 5,
  doneFiles: 1,
  failedFiles: 0,
  totalBytes: 0,
  doneBytes: 0,
  ...p,
});

it('counts the steps of a loader installer, not megabytes', () => {
  useDownloads.setState({ running: true, version: 'Schmiede', progress: progress({ phase: 'loader' }) });
  render(<DownloadStatus />);
  expect(screen.getByRole('status')).toHaveTextContent('Der Mod-Loader wird eingerichtet … Schritt 2 von 5');
  expect(screen.getByRole('status')).not.toHaveTextContent('MB');
  expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '20');
});

it('counts megabytes while the files of the loader are loaded', () => {
  useDownloads.setState({ running: true, version: 'Schmiede', progress: progress({ phase: 'loader', totalBytes: 4_000_000, doneBytes: 1_000_000 }) });
  render(<DownloadStatus />);
  expect(screen.getByRole('status')).toHaveTextContent('1/5 Dateien · 1,0/4,0 MB');
});

it('takes the version Forge recommends, otherwise the newest stable one', () => {
  const list = [{ version: '3-beta', stable: false }, { version: '2', stable: true }, { version: '1', stable: true, recommended: true }];
  expect(defaultLoaderVersion(list)).toBe('1');
  expect(defaultLoaderVersion(list.slice(0, 2))).toBe('2');
  expect(defaultLoaderVersion(list.slice(0, 1))).toBe('3-beta');
  expect(defaultLoaderVersion([])).toBe('');
});
