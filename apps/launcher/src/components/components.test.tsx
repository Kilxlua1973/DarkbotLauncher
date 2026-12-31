import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import type { ReactElement } from 'react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useNav } from '../stores/navigation';
import { readRepoFile } from '../test/repo';
import { useSession } from '../stores/session';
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
    useSession.setState({ confirmedRole: null });
    useNav.setState({ page: 'home' });
  });

  it('zeigt alle Menüpunkte, aber ohne Server-Bestätigung keinen Owner', () => {
    withQuery(<Sidebar />);
    for (const name of ['Start', 'Instanzen', 'DarkBot', 'Mods', 'Welten', 'Cosmetics', 'Freunde', 'Server', 'Einstellungen']) {
      expect(screen.getByRole('button', { name })).toBeInTheDocument();
    }
    expect(screen.queryByRole('button', { name: 'Owner' })).toBeNull();
  });

  it('auch Admins sehen keinen Owner-Punkt', () => {
    useSession.setState({ confirmedRole: 'admin' });
    withQuery(<Sidebar />);
    expect(screen.queryByRole('button', { name: 'Owner' })).toBeNull();
  });

  it('zeigt Owner, wenn der Server „owner“ bestätigt hat', () => {
    useSession.setState({ confirmedRole: 'owner' });
    withQuery(<Sidebar />);
    expect(screen.getByRole('button', { name: 'Owner' })).toBeInTheDocument();
  });

  it('wechselt die Seite per Klick und markiert sie', async () => {
    withQuery(<Sidebar />);
    await userEvent.click(screen.getByRole('button', { name: 'Mods' }));
    expect(useNav.getState().page).toBe('mods');
    expect(screen.getByRole('button', { name: 'Mods' })).toHaveAttribute('aria-current', 'page');
  });
});

describe('PlayButton', () => {
  it('ist ohne Instanz deaktiviert', () => {
    render(<PlayButton instances={[]} selectedId={null} onSelect={() => {}} onPlay={() => {}} />);
    expect(screen.getByRole('button', { name: 'Spielen' })).toBeDisabled();
    expect(screen.getByRole('combobox')).toHaveDisplayValue('Noch keine Instanz');
  });

  it('startet die gewählte Instanz', async () => {
    const onPlay = vi.fn();
    const list = [
      { id: 'a', name: 'Survival', version: '1.21.4' },
      { id: 'b', name: 'PvP', version: '1.8.9' },
    ];
    render(<PlayButton instances={list} selectedId="b" onSelect={() => {}} onPlay={onPlay} />);
    await userEvent.click(screen.getByRole('button', { name: 'Spielen' }));
    expect(onPlay).toHaveBeenCalledWith('b');
  });
});
