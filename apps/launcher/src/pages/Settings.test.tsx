import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import pkg from '../../package.json';
import { CATEGORIES, findSections, SECTIONS, type SectionId } from '../components/settings/sections';
import { useNav } from '../stores/navigation';
import { useNotices } from '../stores/notices';
import { APPEARANCE, useSettings } from '../stores/settings';
import { endRust, fail, mockRust } from '../test/darkbot';
import { ACCENT_PRESETS } from '../theme/accent';
import { Settings } from './Settings';

const SAVED = {
  updates: { channel: 'stable', mode: 'notifyOnly', checkIntervalMin: 30 },
  downloads: { parallel: 8, speedLimitKbps: null, useMirrors: true },
  launchBehavior: 'keepOpen',
};

function show(more: Record<string, unknown> = {}) {
  const rust = mockRust({
    settings_get: SAVED,
    update_status: { state: 'upToDate' },
    java_list: { installed: [], detected: [] },
    storage_usage: { items: [{ key: 'cache', bytes: 5 * 1024 * 1024 }], total: 5 * 1024 * 1024 },
    app_info: { name: 'Darkbot Launcher', version: '0.1.0' },
    storage_open_folder: null,
    ...more,
  });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Settings />
    </QueryClientProvider>,
  );
  return rust;
}

const search = () => screen.getByRole('textbox', { name: 'Einstellungen durchsuchen' });
const headings = () => screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent);

beforeEach(() => {
  useSettings.setState({ language: 'de', themeId: 'darkbot', accentColor: null, fontScale: 1, appearance: APPEARANCE });
  useNav.setState({ page: 'settings', profile: null, past: [], future: [] });
});
afterEach(endRust);

describe('Einstellungen', () => {
  it('zeigt links die Bereiche und rechts den gewählten', async () => {
    show();
    const areas = screen.getByRole('navigation', { name: 'Bereiche' });
    expect(within(areas).getByRole('button', { name: 'Allgemein' })).toHaveAttribute('aria-current', 'page');
    expect(headings()).toEqual(['Sprache', 'Akzentfarbe', 'Verhalten', 'Downloads']);
    await userEvent.click(within(areas).getByRole('button', { name: 'Speicher' }));
    expect(headings()).toEqual(['Speicher']);
    expect(within(areas).getByRole('button', { name: 'Allgemein' })).not.toHaveAttribute('aria-current');
  });

  it('ein Unterpunkt springt zu seinem Abschnitt und nimmt den Fokus mit', async () => {
    const scrolled = vi.spyOn(Element.prototype, 'scrollIntoView');
    show();
    const item = screen.getByRole('button', { name: 'Verhalten' });
    await userEvent.click(item);
    expect(item).toHaveAttribute('aria-current', 'location');
    expect(scrolled.mock.contexts).toEqual([document.getElementById('settings-behavior')]);
    expect(screen.getByRole('heading', { name: 'Verhalten' })).toHaveFocus();
    scrolled.mockRestore();
  });

  it('beim Rollen wandert die Markierung mit, nach einem Klick erst wieder von Hand', async () => {
    show();
    const tops: Record<string, number> = { language: -400, accent: 20, behavior: 300, downloads: 700 };
    for (const [id, top] of Object.entries(tops))
      document.getElementById(`settings-${id}`)!.getBoundingClientRect = () => ({ top }) as DOMRect;
    const pane = document.getElementById('settings-language')!.parentElement!;
    const marked = () => document.querySelector('[aria-current="location"]')?.textContent;
    // jsdom has no layout: without a height the end would be reached at once.
    Object.defineProperty(pane, 'scrollHeight', { value: 2000 });
    expect(marked()).toBe('Sprache');
    fireEvent.scroll(pane, { target: { scrollTop: 400 } });
    expect(marked()).toBe('Akzentfarbe');
    await userEvent.click(screen.getByRole('button', { name: 'Downloads' }));
    fireEvent.scroll(pane, { target: { scrollTop: 500 } });
    expect(marked()).toBe('Downloads');
    fireEvent.wheel(pane);
    fireEvent.scroll(pane, { target: { scrollTop: 450 } });
    expect(marked()).toBe('Akzentfarbe');
    // Ganz unten gilt der letzte, auch wenn er nicht mehr nach oben rücken kann.
    fireEvent.scroll(pane, { target: { scrollTop: 2000 } });
    expect(marked()).toBe('Downloads');
  });

  it('die Suche geht über alle Bereiche', async () => {
    show();
    await userEvent.type(search(), 'papierkorb');
    expect(headings()).toEqual(['Speicher']);
    expect(screen.getByText('Treffer: 1')).toBeInTheDocument();
    await userEvent.clear(search());
    await userEvent.type(search(), 'schriftgrosse');
    expect(headings()).toEqual(['Barrierefreiheit']);
    await userEvent.type(search(), 'xyz');
    expect(screen.getByText('Nichts gefunden.')).toBeInTheDocument();
    expect(screen.queryAllByRole('heading', { level: 2 })).toEqual([]);
    await userEvent.type(search(), '{Escape}');
    expect(search()).toHaveValue('');
    expect(headings()).toHaveLength(4);
    // Nach dem Kreuz kann man gleich weitertippen.
    await userEvent.type(search(), 'papier');
    await userEvent.click(screen.getByRole('button', { name: 'Suche leeren' }));
    await userEvent.keyboard('x');
    expect(search()).toHaveValue('x');
    await userEvent.clear(search());
    // Ein Klick auf einen Bereich beendet die Suche.
    await userEvent.type(search(), 'java');
    await userEvent.click(within(screen.getByRole('navigation', { name: 'Bereiche' })).getByRole('button', { name: 'Java und Versionen' }));
    expect(search()).toHaveValue('');
    expect(headings()).toEqual(['Java', 'Minecraft-Versionen']);
  });

  it('die Suche findet jede Beschriftung, die auf der Seite steht, in beiden Sprachen', async () => {
    useSettings.setState({ accentColor: '#123456' });
    show();
    await screen.findByRole('switch', { name: 'Bei neuer Version Bescheid sagen' });
    let checked = 0;
    const missing: string[] = [];
    for (const language of ['de', 'en'] as const) {
      useSettings.setState({ language });
      for (const { id, sections } of CATEGORIES) {
        const nav = await screen.findByRole('navigation', { name: language === 'de' ? 'Bereiche' : 'Areas' });
        fireEvent.click(nav.querySelectorAll<HTMLButtonElement>(':scope > ul > li > button')[CATEGORIES.findIndex((c) => c.id === id)]!);
        if (id === 'storage') await screen.findByText('5 MB', { selector: 'td.pt-1' });
        for (const section of sections) {
          const labels = document.getElementById(`settings-${section}`)!.querySelectorAll('h2, h3, label, button, option');
          for (const text of [...labels].map((l) => l.textContent.replace('#123456', '').trim()).filter(Boolean)) {
            if (!findSections(text).includes(section)) missing.push(`${section}: ${text}`);
            checked++;
          }
        }
      }
    }
    expect(missing).toEqual([]);
    expect(checked).toBeGreaterThan(80);
  });

  it('jeder Abschnitt steht genau einmal in der Liste', () => {
    const listed: SectionId[] = CATEGORIES.flatMap((c) => [...c.sections]);
    expect([...listed].sort()).toEqual(Object.keys(SECTIONS).sort());
  });

  it('„Zurück“ führt zur Seite davor', async () => {
    useNav.setState({ page: 'home' });
    useNav.getState().go('instances');
    useNav.getState().go('settings');
    useNav.getState().go('settings');
    show();
    await userEvent.click(screen.getByRole('button', { name: 'Zurück' }));
    expect(useNav.getState().page).toBe('instances');
  });

  it('öffnet den Ordner des Launchers und sagt, wenn das nicht ging', async () => {
    let broken = false;
    const { sent } = show({
      storage_open_folder: () => {
        if (broken) throw { code: 'FOLDER_OPEN_FAILED', message: 'x' };
        return null;
      },
    });
    const button = screen.getByRole('button', { name: 'Verzeichnis öffnen' });
    await userEvent.click(button);
    expect(sent('storage_open_folder')).toHaveLength(1);
    expect(screen.queryByRole('alert')).toBeNull();
    broken = true;
    await waitFor(() => expect(button).toBeEnabled());
    await userEvent.click(button);
    expect(await screen.findByRole('alert')).toHaveTextContent('Der Ordner ließ sich nicht öffnen.');
  });

  it('Akzentfarbe: Vorlage, eigene Farbe und zurück zum Theme', async () => {
    show();
    const colors = screen.getByRole('radiogroup', { name: 'Akzentfarbe' });
    expect(within(colors).getAllByRole('radio')).toHaveLength(ACCENT_PRESETS.length + 1);
    expect(within(colors).getByRole('radio', { name: 'Wie im Theme' })).toBeChecked();
    await userEvent.click(within(colors).getByRole('radio', { name: 'Pink' }));
    expect(useSettings.getState().accentColor).toBe('#EC4899');

    await userEvent.click(screen.getByRole('button', { name: /^Eigene/ }));
    const hex = screen.getByRole('textbox', { name: 'Hex' });
    expect(hex).toHaveValue('#EC4899');
    await userEvent.clear(hex);
    await userEvent.type(hex, '#123456');
    expect(useSettings.getState().accentColor).toBe('#EC4899');
    await userEvent.click(screen.getByRole('button', { name: 'Anwenden' }));
    expect(useSettings.getState().accentColor).toBe('#123456');
    expect(screen.queryByRole('dialog')).toBeNull();
    // Keine Vorlage: Dann ist auch keine angekreuzt.
    for (const radio of within(colors).getAllByRole('radio')) expect(radio).not.toBeChecked();
    expect(screen.getByRole('button', { name: /^Eigene/ })).toHaveTextContent('#123456');

    await userEvent.click(screen.getByRole('button', { name: 'Design' }));
    await userEvent.click(screen.getByRole('button', { name: 'Farben des Themes nehmen' }));
    expect(useSettings.getState().accentColor).toBeNull();
  });

  it('die Schriftgröße gilt erst beim Loslassen, sonst läuft der Regler dem Zeiger davon', async () => {
    const scrolled = vi.spyOn(Element.prototype, 'scrollIntoView');
    show();
    await userEvent.click(screen.getByRole('button', { name: 'Design' }));
    const slider = screen.getByRole('slider', { name: 'Schriftgröße' });
    for (const value of ['1.1', '1.3']) fireEvent.change(slider, { target: { value } });
    expect(slider).toHaveAttribute('aria-valuetext', '130 %');
    expect(useSettings.getState().fontScale).toBe(1);
    fireEvent.pointerUp(slider);
    expect(useSettings.getState().fontScale).toBe(1.3);
    await waitFor(() => expect(scrolled.mock.contexts).toEqual([slider]));
    fireEvent.change(slider, { target: { value: '1.4' } });
    fireEvent.keyUp(slider, { key: 'ArrowRight' });
    expect(useSettings.getState().fontScale).toBe(1.4);
    scrolled.mockRestore();
  });

  it('der Hinweis zu Minecraft steht in der gewählten Sprache da', async () => {
    useSettings.setState({ language: 'en' });
    show();
    await userEvent.click(screen.getByRole('button', { name: 'About and legal' }));
    expect(await screen.findByText(/^Not an official Minecraft product/)).toBeInTheDocument();
  });

  it('zeigt im Browser keine Schalter, die dort nichts tun', () => {
    useSettings.setState({ language: 'de' });
    render(
      <QueryClientProvider client={new QueryClient()}>
        <Settings />
      </QueryClientProvider>,
    );
    expect(screen.queryByRole('button', { name: 'Verzeichnis öffnen' })).toBeNull();
    expect(screen.queryByRole('switch')).toBeNull();
    expect(screen.getAllByText('Das geht nur in der Desktop-App.')).toHaveLength(2);
  });
});

describe('Schrift und Startseite', () => {
  const look = () => useSettings.getState().appearance;
  const design = async (more?: Record<string, unknown>) => {
    const rust = show(more);
    await userEvent.click(screen.getByRole('button', { name: 'Design' }));
    return rust;
  };

  it('Schrift, Effekt und Schalter gelten sofort', async () => {
    await design();
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Schriftart' }), 'Schreibmaschine (Mono)');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Effekt auf der Startseite' }), 'Schnee');
    await userEvent.click(screen.getByRole('switch', { name: 'Spielfigur bewegt sich' }));
    await userEvent.click(screen.getByRole('switch', { name: 'Namen in der Seitenleiste' }));
    expect(look()).toEqual({ ...APPEARANCE, font: 'mono', effect: 'snow', figureMoves: false, sidebarLabels: false });
  });

  it('eine eigene Schrift: erst der Name, und nur, was in Schriftnamen vorkommt', async () => {
    await design();
    expect(screen.queryByRole('textbox', { name: 'Name der Schrift' })).toBeNull();
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Schriftart' }), 'Eigene');
    await userEvent.type(screen.getByRole('textbox', { name: 'Name der Schrift' }), 'Comic "Sans"; MS{Enter}');
    expect(look()).toMatchObject({ font: 'own', ownFont: 'Comic Sans MS' });
    expect(screen.getByRole('textbox', { name: 'Name der Schrift' })).toHaveValue('Comic Sans MS');
  });

  it('eigenes Bild wählen und zurück zu unserer Welt', async () => {
    const rust = await design({ 'plugin:dialog|open': '/bilder/meins.png', background_set: 'hintergrund-1.png' });
    expect(screen.queryByRole('button', { name: 'Unsere Welt' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Bild wählen' }));
    expect(await screen.findByText('Du benutzt ein eigenes Bild.')).toBeInTheDocument();
    expect(rust.sent('background_set')).toEqual([{ path: '/bilder/meins.png' }]);
    expect(look().background).toBe('hintergrund-1.png');
    await userEvent.click(screen.getByRole('button', { name: 'Unsere Welt' }));
    expect(look().background).toBe('');
  });

  it('Abbrechen ändert nichts, ein kaputtes Bild wird gesagt', async () => {
    useNotices.setState({ list: [], shown: [] });
    let chosen: string | null = null;
    const rust = await design({ 'plugin:dialog|open': () => chosen, background_set: fail('PICTURE_INVALID') });
    await userEvent.click(screen.getByRole('button', { name: 'Bild wählen' }));
    expect(rust.sent('background_set')).toEqual([]);
    expect(useNotices.getState().list).toEqual([]);
    chosen = '/bilder/kaputt.png';
    await userEvent.click(screen.getByRole('button', { name: 'Bild wählen' }));
    await waitFor(() => expect(useNotices.getState().list).toMatchObject([{ bad: true, text: 'Dieses Bild geht nicht. Nimm PNG, JPG, WebP oder GIF mit höchstens 20 MB.' }]));
    expect(look().background).toBe('');
  });
});

it('shows the licenses of everything the launcher contains', async () => {
  show();
  await userEvent.click(screen.getByRole('button', { name: 'Über und Rechtliches' }));
  await userEvent.click(screen.getByRole('button', { name: 'Lizenzen der verwendeten Bausteine' }));
  const list = await screen.findByRole('region', { name: 'Lizenzen der verwendeten Bausteine' });
  for (const [name, version] of Object.entries(pkg.dependencies)) expect(list).toHaveTextContent(`${name} ${version} (`);
  expect(list).toHaveTextContent(/\btauri 2\.\S+ \(/);
  await userEvent.click(screen.getByRole('button', { name: 'Lizenzen ausblenden' }));
  expect(list).not.toBeInTheDocument();
});
