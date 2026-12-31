import { useState } from 'react';
import { useT } from '../i18n';

/** Copies `text` and says so for a moment. */
export function CopyButton({ text, label }: { text: string; label: string }) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // Not allowed here: the button simply stays as it is.
    }
  };
  return (
    <button type="button" onClick={() => void copy()} className="rounded-dbl border border-border px-3 py-2 text-sm hover:bg-surface-hover">
      {copied ? t('login.copied') : label}
    </button>
  );
}
