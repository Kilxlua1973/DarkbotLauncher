import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useGame } from '../stores/game';
import { useNav } from '../stores/navigation';
import { notify, useNotices, whileBusy } from '../stores/notices';
import { endRust, mockRust } from '../test/darkbot';
import { answers, profile, resetStores, show } from '../test/profiles';
import { Header } from './Header';

beforeEach(resetStores);
afterEach(() => {
  vi.useRealTimers();
  endRust();
});

it('„Zurück“ und „Vor“ gehen den Weg nach, auch die Mausknöpfe dafür', async () => {
  mockRust(answers([]));
  useNav.setState({ page: 'home', past: [], future: [] });
  show(<Header title="Seite" />);
  const [back, forward] = ['Zurück', 'Vor'].map((name) => screen.getByRole('button', { name })) as [HTMLElement, HTMLElement];
  expect(back).toBeDisabled();
  await userEvent.click(screen.getByRole('button', { name: 'Bilder aus dem Spiel' }));
  expect(useNav.getState().page).toBe('gallery');
  await userEvent.click(back);
  expect(useNav.getState().page).toBe('home');
  await userEvent.click(forward);
  expect(useNav.getState().page).toBe('gallery');
  expect(forward).toBeDisabled();
});

describe('laufende Spiele', () => {
  const start = (id: string) => act(() => useGame.getState().onStatus(id, 'running', false));

  it('eines steht mit Zeit und „Beenden“ da', async () => {
    const rust = mockRust(answers([profile('Insel', { runningSince: Math.floor(Date.now() / 1000) - 125 }), profile('Wüste')], { game_stop: null }));
    show(<Header title="Seite" />);
    await waitFor(() => expect(rust.sent('instances_list')).not.toHaveLength(0));
    expect(screen.queryByRole('group', { name: 'Laufende Spiele' })).toBeNull();
    start('Insel-id');
    const box = await screen.findByRole('group', { name: 'Laufende Spiele' });
    expect(box).toHaveTextContent(/Insel.*2:0\d/);
    await userEvent.click(within(box).getByRole('button', { name: 'Insel beenden' }));
    expect(rust.sent('game_stop')).toEqual([{ id: 'Insel-id' }]);
  });

  it('mehrere klappen auf, jedes hat seinen eigenen Knopf', async () => {
    const rust = mockRust(answers([profile('Insel'), profile('Wüste')], { game_stop: null }));
    show(<Header title="Seite" />);
    start('Insel-id');
    start('Wüste-id');
    await userEvent.click(await screen.findByRole('button', { name: '2 Spiele laufen' }));
    await userEvent.click(screen.getByRole('button', { name: 'Wüste beenden' }));
    expect(rust.sent('game_stop')).toEqual([{ id: 'Wüste-id' }]);
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('button', { name: 'Wüste beenden' })).toBeNull();
  });
});

describe('Meldungen', () => {
  const shown = () => screen.queryAllByRole('status').flatMap((s) => [...s.querySelectorAll('.dbl-toast p')].map((p) => p.textContent));

  it('verschwinden von selbst, die Glocke behält sie', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    mockRust(answers([]));
    show(<Header title="Seite" />);
    act(() => void notify('Kurz'));
    act(() => void notify('Mit Knopf', { undo: async () => undefined }));
    // Die neueste steht unten.
    expect(shown()).toEqual(['Kurz', 'Mit Knopf']);
    await act(() => vi.advanceTimersByTimeAsync(5100));
    // Was sich rückgängig machen lässt, bleibt länger stehen.
    expect(shown()).toEqual(['Mit Knopf']);
    await act(() => vi.advanceTimersByTimeAsync(7500));
    expect(shown()).toEqual([]);
    await user.click(screen.getByRole('button', { name: 'Meldungen: 2 neu' }));
    const bell = within(screen.getByRole('region', { name: 'Meldungen' }));
    expect(bell.getAllByRole('listitem').map((li) => li.textContent)).toEqual([expect.stringContaining('Mit Knopf'), expect.stringContaining('Kurz')]);
    expect(screen.getByRole('button', { name: 'Meldungen' })).toBeInTheDocument();
    await user.click(bell.getByRole('button', { name: 'Alle entfernen' }));
    expect(bell.getByText('Keine Meldungen.')).toBeInTheDocument();
  });

  it('wer darauf zeigt, dem läuft sie nicht weg', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    mockRust(answers([]));
    show(<Header title="Seite" />);
    act(() => void notify('Lies mich'));
    await user.hover(screen.getByText('Lies mich'));
    await act(() => vi.advanceTimersByTimeAsync(20_000));
    expect(shown()).toEqual(['Lies mich']);
    await user.unhover(screen.getByText('Lies mich'));
    await act(() => vi.advanceTimersByTimeAsync(5100));
    expect(shown()).toEqual([]);
  });

  it('„Rückgängig“ geht nur einmal; ging es nicht, steht der Grund da', async () => {
    mockRust(answers([]));
    show(<Header title="Seite" />);
    act(() => void notify('Weg', { undo: async () => Promise.reject({ code: 'INSTANCE_NOT_FOUND', message: 'x' }) }));
    await userEvent.click(screen.getByRole('button', { name: 'Rückgängig' }));
    await waitFor(() => expect(shown()).toEqual(['Dieses Profil gibt es nicht mehr.']));
    expect(useNotices.getState().list.map((n) => [n.bad, n.undo])).toEqual([[true, undefined], [false, undefined]]);
  });

  it('was dauert, bleibt stehen und wird nicht verdrängt', async () => {
    let done: (n: number) => void = () => {};
    const work = whileBusy('Dauert …', () => new Promise<number>((r) => (done = r)));
    for (const text of ['1', '2', '3', '4']) notify(text);
    const { list, shown: ids } = useNotices.getState();
    expect(ids.map((id) => list.find((n) => n.id === id)?.text)).toEqual(['Dauert …', '2', '3', '4']);
    // Zum Lesen gibt es an ihr nichts: Sie zählt nicht als neu und lässt sich nicht wegräumen.
    expect(useNotices.getState().unread).toBe(4);
    useNotices.getState().clear();
    expect(useNotices.getState().list.map((n) => n.text)).toEqual(['Dauert …']);
    done(7);
    expect(await work).toBe(7);
    expect(useNotices.getState().list).toEqual([]);
  });
});
