import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { JAVA_ERROR_CODES } from '../../lib/java';
import { de } from '../../i18n/de';
import { en } from '../../i18n/en';
import { JavaSettings } from './JavaSettings';

const tauri = vi.hoisted(() => ({ desktop: true }));
vi.mock('../../lib/tauri', async (orig) => ({
  ...(await orig<typeof import('../../lib/tauri')>()),
  isTauri: () => tauri.desktop,
}));

const api = vi.hoisted(() => ({ listJava: vi.fn(), probeJava: vi.fn() }));
vi.mock('../../lib/java', async (orig) => ({
  ...(await orig<typeof import('../../lib/java')>()),
  listJava: api.listJava,
  probeJava: api.probeJava,
}));

function renderIt() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <JavaSettings />
    </QueryClientProvider>,
  );
}

describe('JavaSettings', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    tauri.desktop = true;
  });

  it('zeigt installierte und gefundene Java-Versionen', async () => {
    api.listJava.mockResolvedValue({
      installed: [{ major: 21, version: '21.0.13', source: 'adoptium', path: '/data/java/adoptium/21/bin/java' }],
      detected: [{ major: 17, version: '17.0.9', vendor: 'Eclipse Adoptium', arch: 'amd64', path: '/usr/lib/jvm/17/bin/java' }],
    });
    renderIt();
    expect(await screen.findByText(/Java 21 · 21.0.13 · Adoptium \(Eclipse Temurin\)/)).toBeInTheDocument();
    expect(screen.getByText(/Java 17 · 17.0.9 · Eclipse Adoptium/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Neu suchen' }));
    expect(api.listJava).toHaveBeenCalledTimes(2);
  });

  it('sagt, dass Java von selbst kommt, wenn noch keins da ist', async () => {
    api.listJava.mockResolvedValue({ installed: [], detected: [] });
    renderIt();
    expect(await screen.findByText(/kommt automatisch mit der ersten Version/)).toBeInTheDocument();
    expect(screen.getByText('Keins gefunden.')).toBeInTheDocument();
  });

  it('prüft einen Pfad und übersetzt Fehler', async () => {
    api.listJava.mockResolvedValue({ installed: [], detected: [] });
    api.probeJava.mockResolvedValueOnce({ major: 8, version: '1.8.0_432', vendor: 'Temurin', arch: 'amd64', path: '/j/bin/java' });
    api.probeJava.mockRejectedValueOnce({ code: 'java_not_found', message: 'x' });
    renderIt();
    const input = screen.getByRole('textbox', { name: 'Java-Pfad prüfen' });
    await userEvent.type(input, '/j/bin/java');
    await userEvent.click(screen.getByRole('button', { name: 'Prüfen' }));
    expect(api.probeJava).toHaveBeenCalledWith('/j/bin/java');
    expect(await screen.findByText('Java 8 funktioniert (Temurin, amd64).')).toBeInTheDocument();

    await userEvent.clear(input);
    await userEvent.type(input, '/bin/rm');
    await userEvent.click(screen.getByRole('button', { name: 'Prüfen' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Die Datei muss java, java.exe oder javaw.exe heißen');
  });

  it('erklärt die Browser-Vorschau', () => {
    tauri.desktop = false;
    renderIt();
    expect(screen.getByText(/nur in der Desktop-App/)).toBeInTheDocument();
    expect(api.listJava).not.toHaveBeenCalled();
  });

  it('jeder Java-Fehlercode aus Rust hat einen Text (DE und EN)', () => {
    for (const code of JAVA_ERROR_CODES) {
      expect(de).toHaveProperty(`javaError.${code}`);
      expect(en).toHaveProperty(`javaError.${code}`);
    }
  });
});
