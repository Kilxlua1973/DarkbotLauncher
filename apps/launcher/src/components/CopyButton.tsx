import { useState } from 'react';
import { useT } from '../i18n';

/** Copies `text` and says so for a moment. */
export function CopyButton({ text, label, small = false }: { text: string | (() => string); label: string; small?: boolean }) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(typeof text === 'string' ? text : text());
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // Not allowed here: the button simply stays as it is.
    }
  };
  return (
    <button type="button" onClick={() => void copy()} className={`dbl-btn dbl-btn--second ${small ? 'dbl-btn--small' : ''}`}>
      {copied ? t('login.copied') : label}
    </button>
  );
}
