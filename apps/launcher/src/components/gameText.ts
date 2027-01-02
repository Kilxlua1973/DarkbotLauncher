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
        // „Dieses Paket geht nicht: …“ – der Grund steht hinter dem Doppelpunkt und soll nicht verloren gehen.
        const why = e.code === 'PACK_INVALID' ? e.message.split(/: (.*)/s)[1]?.replace(/\.$/, '') : undefined;
        if (key in MESSAGES.de) return why ? `${t(key)} ${t('pack.why', { why })}` : t(key);
      }
    }
    return errorMessage(e);
  };
}

/** For install runs: like {@link useGameErrorText}; for the general codes `error` and
 * `network` Rust's message follows as detail, because it names the cause (file, server, HTTP status). */
export function useInstallErrorText() {
  const text = useGameErrorText();
  return (e: unknown): string =>
    isCommandError(e) && (e.code === 'error' || e.code === 'network') && e.message ? `${text(e)} (${e.message})` : text(e);
}
