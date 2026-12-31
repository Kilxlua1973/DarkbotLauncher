import { focusManager, MutationObserver, onlineManager, QueryObserver } from '@tanstack/react-query';
import { emit } from '@tauri-apps/api/event';
import { clearMocks, mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createQueryClient, reread, watchWindow } from './queryClient';

afterEach(() => onlineManager.setOnline(true));

it('asks the Rust side without a network, too', async () => {
  onlineManager.setOnline(false);
  const client = createQueryClient();
  await expect(client.fetchQuery({ queryKey: ['instances'], queryFn: async () => 'da' })).resolves.toBe('da');
  await expect(new MutationObserver(client, { mutationFn: async () => 'angelegt' }).mutate()).resolves.toBe('angelegt');
});

describe('reading again after an event', () => {
  function watch() {
    const client = createQueryClient();
    const answers: ((value: string) => void)[] = [];
    const seen = new QueryObserver(client, { queryKey: ['stand'], queryFn: () => new Promise<string>((done) => answers.push(done)), staleTime: Infinity });
    const stop = seen.subscribe(() => undefined);
    return { client, answers, stop, data: () => seen.getCurrentResult().data };
  }

  it('does not settle for the very first answer, which may be old by now', async () => {
    const { client, answers, stop, data } = watch();
    const done = reread(client, ['stand']);
    await vi.waitFor(() => expect(answers).toHaveLength(2));
    answers[0]!('alt');
    answers[1]!('neu');
    await done;
    expect(data()).toBe('neu');
    stop();
  });

  it('later on the old answer stays until the new one is there', async () => {
    const { client, answers, stop, data } = watch();
    answers[0]!('alt');
    await vi.waitFor(() => expect(data()).toBe('alt'));
    const done = reread(client, ['stand']);
    await vi.waitFor(() => expect(answers).toHaveLength(2));
    expect(data()).toBe('alt');
    answers[1]!('neu');
    await done;
    expect(data()).toBe('neu');
    stop();
  });
});

describe('polling and the window', () => {
  afterEach(() => {
    vi.useRealTimers();
    clearMocks();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
    focusManager.setEventListener(() => undefined);
    focusManager.setFocused(undefined);
  });

  it('rests while the window is minimized or in the tray', async () => {
    vi.useFakeTimers();
    const state = { minimized: false, visible: true };
    mockWindows('main');
    mockIPC(
      (cmd) => {
        if (cmd === 'plugin:window|is_minimized') return state.minimized;
        if (cmd === 'plugin:window|is_visible') return state.visible;
        throw new Error(cmd);
      },
      { shouldMockEvents: true },
    );
    const change = async (next: Partial<typeof state>, event: string | null) => {
      Object.assign(state, next);
      if (event) await emit(event, event === 'tauri://resize' ? { width: 1, height: 1 } : null);
      await vi.advanceTimersByTimeAsync(0);
    };

    watchWindow();
    const queryFn = vi.fn(async () => 'Stand');
    const stop = new QueryObserver(createQueryClient(), { queryKey: ['x'], queryFn, refetchInterval: 1000 }).subscribe(() => undefined);
    await vi.advanceTimersByTimeAsync(2100);
    expect(queryFn).toHaveBeenCalledTimes(3);

    // Windows meldet beim Verkleinern nur eine neue Größe; für die Seite bleibt alles „sichtbar“.
    await change({ minimized: true }, 'tauri://resize');
    await vi.advanceTimersByTimeAsync(10_000);
    expect(queryFn).toHaveBeenCalledTimes(3);
    await change({ minimized: false }, 'tauri://focus');
    await vi.advanceTimersByTimeAsync(1000);
    expect(queryFn).toHaveBeenCalledTimes(4);

    // In den Tray, während ein anderes Fenster vorn ist: kein Ereignis, das merkt erst der Zeitgeber.
    await change({ visible: false }, null);
    await vi.advanceTimersByTimeAsync(30_000);
    const seen = queryFn.mock.calls.length;
    await vi.advanceTimersByTimeAsync(60_000);
    expect(queryFn).toHaveBeenCalledTimes(seen);
    stop();
  });
});
