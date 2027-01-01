import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen } from '@testing-library/react';
import type { ReactElement } from 'react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { InstanceView } from '../lib/game';
import { useNav } from '../stores/navigation';
import { useSettings } from '../stores/settings';
import { readRepoFile } from '../test/repo';
import { Logo } from './Logo';
import { PlayButton } from './PlayButton';
import { Sidebar } from './Sidebar';

const logoSvg = readRepoFile('branding/logo.svg');
const withQuery = (ui: ReactElement) =>
  render(<QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>{ui}</QueryClientProvider>);
const svgPaths = [...logoSvg.matchAll(/d="([^"]+)"/g)].map((m) => m[1]);

describe('Logo', () => {
  it('nutzt exakt die Pfade aus branding/logo.svg', () => {
    const { container } = render(<Logo />);
    const svg = container.querySelector('svg')!;
    expect(svg.getAttribute('viewBox')).toBe('0 0 16 16');
    expect(svg.getAttribute('shape-rendering')).toBe('crispEdges');
    const ds = [...svg.querySelectorAll('path')].map((p) => p.getAttribute('d'));
    // Antenne + Augen sind zusammen genau der eine Cyan-Pfad des Originals.
    const merged = [ds[0], ds[1], ds[2], ds[3], `${ds[4]} ${ds[5]}`, ds[6]];
    expect(merged).toEqual(svgPaths);
  });

  it('zeigt die geschlossenen Augen nur in der Animation', () => {
    const { container, rerender } = render(<Logo />);
    expect(container.querySelector('.dbl-logo__eyes-closed')).toBeNull();
    rerender(<Logo animated />);
    expect(container.querySelector('.dbl-logo__eyes-closed')).not.toBeNull();
    expect(container.querySelector('svg')).toHaveClass('dbl-logo--animated');
  });
});

describe('Sidebar', () => {
  beforeEach(() => {
    useNav.setState({ page: 'home' });
  });

  it('zeigt nur Seiten, auf denen es etwas zu tun gibt', () => {
    withQuery(<Sidebar />);
    expect(screen.getAllByRole('listitem').map((li) => li.textContent)).toEqual(['Start', 'Profile', 'Mods', 'Skins', 'Capes', 'Shop', 'DarkBot', 'Einstellungen']);
  });

  it('wechselt die Seite per Klick und markiert sie', async () => {
    withQuery(<Sidebar />);
    await userEvent.click(screen.getByRole('button', { name: 'Profile' }));
    expect(useNav.getState().page).toBe('instances');
    expect(screen.getByRole('button', { name: 'Profile' })).toHaveAttribute('aria-current', 'page');
    // Ein offenes Profil gehört zu dieser Seite.
    act(() => useNav.getState().go('profile', { profile: 'a' }));
    expect(screen.getByRole('button', { name: 'Profile' })).toHaveAttribute('aria-current', 'page');
  });

  it('sagt ohne Beschriftung beim Zeigen, was es ist', () => {
    withQuery(<Sidebar />);
    expect(screen.getByRole('button', { name: 'Mods' })).not.toHaveAttribute('title');
    act(() => useSettings.getState().setAppearance({ sidebarLabels: false }));
    expect(screen.getByRole('button', { name: 'Mods' })).toHaveAttribute('title', 'Mods');
    act(() => useSettings.getState().setAppearance({ sidebarLabels: true }));
  });
});

describe('PlayButton', () => {
  const profile = (id: string, name: string, minecraft: string, loader = 'vanilla'): InstanceView => ({ id, name, minecraft, loader, favorite: false, group: null, lastPlayedAt: null, playtimeSecs: 0, running: false });

  it('spielt ohne Profil die neueste Version', async () => {
    const onPlay = vi.fn();
    render(<PlayButton profiles={[]} selected={null} onSelect={() => {}} onPlay={onPlay} label="Spielen" disabled={false} />);
    expect(screen.getByRole('combobox')).toHaveDisplayValue('Neueste Version');
    await userEvent.click(screen.getByRole('button', { name: 'Spielen' }));
    expect(onPlay).toHaveBeenCalled();
  });

  it('zeigt das gewählte Profil und meldet eine andere Wahl', async () => {
    const onSelect = vi.fn();
    const list = [profile('a', 'Survival', '1.21.4'), profile('b', 'PvP', '1.8.9', 'fabric')];
    render(<PlayButton profiles={list} selected={list[1]!} onSelect={onSelect} onPlay={() => {}} label="Wird geladen …" disabled />);
    expect(screen.getByRole('combobox')).toHaveDisplayValue('PvP · 1.8.9');
    expect(screen.getByText('1.8.9 · Fabric')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Wird geladen …' })).toBeDisabled();
    await userEvent.selectOptions(screen.getByRole('combobox'), 'a');
    expect(onSelect).toHaveBeenCalledWith('a');
  });
});
