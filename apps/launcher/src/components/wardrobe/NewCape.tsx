// „Neues Cape“: Aus einem Bild wird ein Cape, und die Figur daneben trägt es schon.
import { useMemo, useState } from 'react';
import { useT } from '../../i18n';
import { drawCape, edgeColor, looksReady, sheetOf, type Design, type Drawn } from '../../lib/capeArt';
import { Figure3D, type Look } from '../Figure';
import { Icon } from '../Icon';
import { ColorPicker } from '../settings/ColorPicker';
import { Choice, Dialog, Labelled, Switch } from '../ui';

export interface RawCape {
  name: string;
  image: HTMLImageElement;
}

interface Props {
  raw: RawCape;
  /** Die Figur, die es anprobiert. */
  look: Look;
  busy: boolean;
  onSave: (name: string, cape: Drawn, wear: boolean) => void;
  onClose: () => void;
}

export function NewCape({ raw, look, busy, onSave, onClose }: Props) {
  const t = useT();
  const { image } = raw;
  const [name, setName] = useState(raw.name);
  const [design, setDesign] = useState<Design>(() => ({ ready: looksReady(image), fit: 'fill', color: edgeColor(image), wings: true }));
  const [wings, setWings] = useState(false);
  const [picking, setPicking] = useState(false);
  const change = (more: Partial<Design>) => setDesign((now) => ({ ...now, ...more }));
  const cape = useMemo(() => drawCape(image, design), [image, design]);
  const save = (wear: boolean) => name.trim() && onSave(name.trim(), cape, wear);
  return (
    <Dialog title={t('capes.new')} onClose={onClose} width={720} busy={busy} sticky>
      <form
        className="grid grid-cols-[auto_1fr] items-start gap-6"
        onSubmit={(e) => {
          e.preventDefault();
          save(true);
        }}
      >
        <div className="dbl-stage">
          <Figure3D look={{ ...look, cape: cape.url, wings: wings && cape.wings }} height={250} behind label={t('skins.figure', { name })} />
          <button type="button" aria-pressed={wings && cape.wings} disabled={!cape.wings} onClick={() => setWings(!wings)} className="dbl-btn dbl-btn--second dbl-btn--small">
            <Icon name="wings" size={12} />
            {t(wings && cape.wings ? 'capes.asCape' : 'capes.asWings')}
          </button>
        </div>
        <div className="grid min-w-0 grid-cols-1 gap-4">
          <Labelled label={t('instances.name')}>{(id) => <input id={id} data-focus required maxLength={40} value={name} onChange={(e) => setName(e.target.value)} className="dbl-input" />}</Labelled>
          {sheetOf(image.naturalWidth, image.naturalHeight) && (
            <Choice label={t('capes.kind')} value={design.ready ? 'ready' : 'picture'} options={[{ id: 'ready', label: t('capes.kind.ready') }, { id: 'picture', label: t('capes.kind.picture') }]} onChange={(kind) => change({ ready: kind === 'ready' })} />
          )}
          {design.ready ? (
            <p className="text-sm text-text-muted">{t(cape.wings ? 'capes.readyWings' : 'capes.readyNoWings')}</p>
          ) : (
            <>
              <Choice label={t('capes.fit')} value={design.fit} options={[{ id: 'fill', label: t('capes.fit.fill') }, { id: 'whole', label: t('capes.fit.whole') }]} onChange={(fit) => change({ fit })} />
              <label className="flex items-center justify-between gap-4">
                <span>
                  {t('capes.onWings')}
                  <span className="block text-xs text-text-muted">{t('capes.onWingsHint')}</span>
                </span>
                <Switch label={t('capes.onWings')} checked={design.wings} onChange={(on) => change({ wings: on })} />
              </label>
            </>
          )}
          <Labelled label={t('capes.color')} hint={t('capes.colorHint')}>
            {(id) => (
              <button id={id} type="button" aria-haspopup="dialog" onClick={() => setPicking(true)} className="dbl-input flex items-center gap-3 text-left">
                <span className="size-5 border border-border" style={{ background: design.color }} aria-hidden="true" />
                {design.color.toUpperCase()}
              </button>
            )}
          </Labelled>
          <div className="dbl-foot mt-2">
            <button type="button" disabled={busy || !name.trim()} onClick={() => save(false)} className="dbl-btn dbl-btn--second">
              {t('capes.save')}
            </button>
            <button type="submit" disabled={busy || !name.trim()} className="dbl-btn dbl-btn--glow">
              <Icon name="check" size={12} />
              {t('capes.saveAndWear')}
            </button>
          </div>
        </div>
      </form>
      {picking && (
        <ColorPicker
          color={design.color}
          onClose={() => setPicking(false)}
          onApply={(color) => {
            change({ color });
            setPicking(false);
          }}
        />
      )}
    </Dialog>
  );
}
