// Bild eines Profils wählen: eines der Pixelbilder oder eine eigene Datei.
import { useMutation } from '@tanstack/react-query';
import { open } from '@tauri-apps/plugin-dialog';
import { useId } from 'react';
import { useT, type MessageKey } from '../../i18n';
import { readPicture } from '../../lib/content';
import { squarePng } from '../../lib/crop';
import { useGameErrorText } from '../gameText';
import { Icon } from '../Icon';
import { Frame, PIXEL_PICTURES, PixelArt, type PixelPicture } from '../Picture';
import { Alert } from '../ui';

/** `data`: das eigene Bild als PNG (base64), schon quadratisch. */
export type PictureChoice = { kind: 'builtin'; name: PixelPicture } | { kind: 'own'; data: string };

interface Props {
  value: PictureChoice | null;
  onChange: (v: PictureChoice) => void;
  /** Das Bild, das es schon hat und das sonst nicht zur Wahl steht. */
  current?: React.ReactNode;
}

export function PicturePicker({ value, onChange, current }: Props) {
  const t = useT();
  const name = useId();
  const errText = useGameErrorText();
  const own = useMutation({
    mutationFn: async () => {
      const path = await open({ multiple: false, directory: false, filters: [{ name: t('picture.files'), extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'] }] });
      if (typeof path !== 'string') return;
      onChange({ kind: 'own', data: await squarePng(await readPicture(path)) });
    },
  });
  return (
    <div>
      <div role="radiogroup" aria-label={t('picture.title')} className="dbl-pictures">
        {current && value === null && <span className="dbl-pictures__chosen">{current}</span>}
        {value?.kind === 'own' && (
          <span role="img" aria-label={t('picture.own')} className="dbl-pictures__chosen">
            <Frame size={48}>
              <img src={`data:image/png;base64,${value.data}`} alt="" />
            </Frame>
          </span>
        )}
        {PIXEL_PICTURES.map((p) => (
          <label key={p} title={t(`picture.${p}` as MessageKey)}>
            <input
              type="radio"
              name={name}
              aria-label={t(`picture.${p}` as MessageKey)}
              checked={value?.kind === 'builtin' && value.name === p}
              onChange={() => onChange({ kind: 'builtin', name: p })}
              className="sr-only"
            />
            <PixelArt name={p} size={48} />
          </label>
        ))}
        <button type="button" disabled={own.isPending} onClick={() => own.mutate()} aria-label={t('picture.choose')} title={t('picture.choose')} className="dbl-pictures__own">
          <Icon name="picture" size={18} />
        </button>
      </div>
      {own.error != null && <Alert>{own.error instanceof Error ? t('launchError.PICTURE_INVALID') : errText(own.error)}</Alert>}
    </div>
  );
}
