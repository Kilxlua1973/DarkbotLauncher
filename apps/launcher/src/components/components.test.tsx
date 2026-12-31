import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import type { ReactElement } from 'react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useNav } from '../stores/navigation';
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
    expect(screen.getAllByRole('listitem').map((li) => li.textContent)).toEqual(['Start', 'Instanzen', 'DarkBot', 'Einstellungen']);
  });

  it('wechselt die Seite per Klick und markiert sie', async () => {
    withQuery(<Sidebar />);
    await userEvent.click(screen.getByRole('button', { name: 'Instanzen' }));
    expect(useNav.getState().page).toBe('instances');
    expect(screen.getByRole('button', { name: 'Instanzen' })).toHaveAttribute('aria-current', 'page');
  });
});

describe('PlayButton', () => {
  it('spielt ohne Instanz die neueste Version', async () => {
    const onPlay = vi.fn();
    render(<PlayButton instances={[]} selected={null} onSelect={() => {}} onPlay={onPlay} label="Spielen" disabled={false} />);
    expect(screen.getByRole('combobox')).toHaveDisplayValue('Neueste Version');
    await userEvent.click(screen.getByRole('button', { name: 'Spielen' }));
    expect(onPlay).toHaveBeenCalled();
  });

  it('zeigt die gewählte Instanz und meldet eine andere Wahl', async () => {
    const onSelect = vi.fn();
    const list = [
      { id: 'a', name: 'Survival', version: '1.21.4' },
      { id: 'b', name: 'PvP', version: '1.8.9' },
    ];
    render(<PlayButton instances={list} selected={list[1]!} onSelect={onSelect} onPlay={() => {}} label="Wird geladen …" disabled />);
    expect(screen.getByRole('combobox')).toHaveDisplayValue('PvP · 1.8.9');
    expect(screen.getByRole('button', { name: 'Wird geladen …' })).toBeDisabled();
    await userEvent.selectOptions(screen.getByRole('combobox'), 'a');
    expect(onSelect).toHaveBeenCalledWith('a');
  });
});
