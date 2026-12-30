import { MutationObserver, onlineManager } from '@tanstack/react-query';
import { afterEach, expect, it } from 'vitest';
import { createQueryClient } from './queryClient';

afterEach(() => onlineManager.setOnline(true));

it('asks the Rust side without a network, too', async () => {
  onlineManager.setOnline(false);
  const client = createQueryClient();
  await expect(client.fetchQuery({ queryKey: ['instances'], queryFn: async () => 'da' })).resolves.toBe('da');
  await expect(new MutationObserver(client, { mutationFn: async () => 'angelegt' }).mutate()).resolves.toBe('angelegt');
});
