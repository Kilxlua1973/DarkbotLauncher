// Turns an error from a game/instance command into a translated text.
import { MESSAGES, useT, type MessageKey } from '../i18n';
import { errorMessage, isCommandError } from '../lib/accounts';
import { javaErrorKey } from '../lib/java';

export function useGameErrorText() {
  const t = useT();
  return (e: unknown): string => {
    const java = javaErrorKey(e);
    if (java) return t(java);
    if (isCommandError(e)) {
      for (const prefix of ['launchError', 'authError']) {
        const key = `${prefix}.${e.code}` as MessageKey;
        if (key in MESSAGES.de) return t(key);
      }
    }
    return errorMessage(e);
  };
}
