// Skins und Capes: was das Minecraft-Konto trägt, und die eigenen Capes auf diesem Computer.
import { useQuery } from '@tanstack/react-query';
import type { AccountSummary } from '../../lib/accounts';
import { CAPES_KEY, listCapes } from '../../lib/capes';
import { capePicture } from '../../lib/pictures';
import { getWardrobe, wardrobeKey, type Wardrobe } from '../../lib/skins';
import { isTauri } from '../../lib/tauri';

/** Bis Minecraft antwortet (oder ohne Netz) gilt, was der Launcher schon vom Konto weiß. */
export function useWardrobe(account: AccountSummary | null) {
  const id = account?.id ?? '';
  const asked = useQuery({ queryKey: wardrobeKey(id), queryFn: () => getWardrobe(id), enabled: account !== null });
  const worn: Wardrobe = asked.data ?? { skinUrl: account?.skinUrl ?? null, skinModel: account?.skinModel ?? 'classic', capes: [] };
  return { asked, worn, cape: asked.data ? (worn.capes.find((c) => c.worn)?.url ?? null) : (account?.capeUrl ?? null) };
}

export const useOwnCapes = () => useQuery({ queryKey: CAPES_KEY, queryFn: listCapes, enabled: isTauri() });

/** Was man an sich selbst sieht: das eigene Cape, sonst das vom Minecraft-Konto. */
export function useSeenCape(account: string | null | undefined): string | null {
  const worn = useOwnCapes().data?.worn;
  return (worn ? capePicture(worn) : account) ?? null;
}
