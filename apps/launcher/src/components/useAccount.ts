// Das Konto, mit dem gespielt wird.
import { useQuery } from '@tanstack/react-query';
import { activeAccount, listAccounts, type AccountSummary } from '../lib/accounts';
import { ACCOUNTS_KEY } from './AccountMenu';

/** `null`: niemand ist angemeldet. `undefined`: noch nicht geladen. */
export function useAccount(): AccountSummary | null | undefined {
  const accounts = useQuery({ queryKey: ACCOUNTS_KEY, queryFn: listAccounts });
  return accounts.data && activeAccount(accounts.data.accounts);
}
