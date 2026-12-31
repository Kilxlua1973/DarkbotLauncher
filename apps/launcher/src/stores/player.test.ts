import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useDownloads } from './downloads';
import { useGame } from './game';
import { usePlayer } from './player';

const game = vi.hoisted(() => ({ createInstance: vi.fn(), needsFiles: vi.fn(), launchGame: vi.fn() }));
vi.mock('../lib/game', async (orig) => ({ ...(await orig<typeof import('../lib/game')>()), ...game }));
const versions = vi.hoisted(() => ({ listVersions: vi.fn(), installInstance: vi.fn() }));
vi.mock('../lib/versions', async (orig) => ({ ...(await orig<typeof import('../lib/versions')>()), ...versions }));

const inst = { id: 'a', name: 'Survival' };
const { play, playNewest } = usePlayer.getState();
/** What happened, in order. */
let steps: string[] = [];

beforeEach(() => {
  vi.resetAllMocks();
  steps = [];
  usePlayer.setState({ pending: null, error: null });
  useGame.setState({ slots: {}, selected: null });
  useDownloads.setState({ running: false, version: null, instance: null, progress: null, result: null, error: null, cancelled: false });
  game.needsFiles.mockResolvedValue(false);
  game.launchGame.mockImplementation(async (id: string) => void steps.push(`start ${id}`));
  game.createInstance.mockImplementation(async (name: string, version: string) => {
    steps.push(`create ${name} ${version}`);
    return { ...inst, name };
  });
  versions.installInstance.mockImplementation(async (id: string) => {
    steps.push(`load ${id}`);
    return { version: 'x', javaMajor: 25, downloaded: 1, skipped: 0, bytes: 1 };
  });
  versions.listVersions.mockResolvedValue({ latestRelease: '26.4.1', versions: [] });
});

describe('play', () => {
  it('starts right away when everything is there', async () => {
    await play(inst);
    expect(steps).toEqual(['start a']);
  });

  it('loads what is missing first', async () => {
    game.needsFiles.mockResolvedValue(true);
    await play(inst);
    expect(steps).toEqual(['load a', 'start a']);
    // The game starts now: how many files that were, nobody needs to read any more.
    expect(useDownloads.getState()).toMatchObject({ instance: 'a', running: false, result: null });
  });

  it.each([
    [{ code: 'network', message: 'x' }, { error: { code: 'network', message: 'x' } }],
    [{ code: 'cancelled', message: 'x' }, { cancelled: true, error: null }],
  ])('does not start without the files (%o)', async (problem, shown) => {
    game.needsFiles.mockResolvedValue(true);
    versions.installInstance.mockRejectedValue(problem);
    await play(inst);
    expect(steps).toEqual([]);
    expect(useDownloads.getState()).toMatchObject({ instance: 'a', running: false, ...shown });
  });

  it('takes the error of the last start away at once', async () => {
    useGame.getState().showError('a', { code: 'network', message: 'x' });
    game.needsFiles.mockResolvedValue(true);
    versions.installInstance.mockImplementation(async () => {
      expect(useGame.getState().slots.a?.error).toBeNull();
      throw { code: 'cancelled', message: 'x' };
    });
    await play(inst);
    expect(useGame.getState().slots.a?.error).toBeNull();
    expect(versions.installInstance).toHaveBeenCalledOnce();
  });

  it('leaves every other problem to the start, which tells it', async () => {
    game.needsFiles.mockRejectedValue({ code: 'INSTANCE_NOT_FOUND', message: 'x' });
    await play(inst);
    expect(steps).toEqual(['start a']);
  });

  it('a second click changes nothing', async () => {
    game.needsFiles.mockResolvedValue(true);
    const first = play(inst);
    expect(usePlayer.getState().pending).toBe('a');
    await Promise.all([first, play(inst), playNewest()]);
    expect(steps).toEqual(['load a', 'start a']);
    useDownloads.setState({ running: true });
    await play(inst);
    await playNewest();
    expect(steps).toHaveLength(2);
  });
});

describe('play without an instance', () => {
  it('creates one with the newest version, loads and starts it', async () => {
    game.needsFiles.mockResolvedValue(true);
    const done = playNewest();
    expect(usePlayer.getState().pending).toBe('new');
    await done;
    expect(steps).toEqual(['create Minecraft 26.4.1 26.4.1', 'load a', 'start a']);
    expect(useDownloads.getState().version).toBe('Minecraft 26.4.1');
    expect(usePlayer.getState()).toMatchObject({ pending: null, error: null });
  });

  it('tells why that did not work, and can be tried again', async () => {
    const error = { code: 'network', message: 'x' };
    versions.listVersions.mockRejectedValueOnce(error);
    await playNewest();
    expect(usePlayer.getState()).toMatchObject({ pending: null, error });
    game.createInstance.mockRejectedValueOnce({ code: 'INSTANCE_IO', message: 'x' });
    await playNewest();
    expect(usePlayer.getState().error).toMatchObject({ code: 'INSTANCE_IO' });
    expect(steps).toEqual([]);
    await playNewest();
    expect(usePlayer.getState().error).toBeNull();
    expect(steps.at(-1)).toBe('start a');
  });
});
