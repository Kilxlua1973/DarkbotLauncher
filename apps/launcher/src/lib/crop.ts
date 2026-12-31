/** Schneidet die Mitte eines Bildes quadratisch aus. Antwort: PNG als base64, ohne `data:`-Vorsatz. */
export async function squarePng(source: string, side = 256): Promise<string> {
  const image = new Image();
  image.src = source;
  await image.decode();
  const { naturalWidth: w, naturalHeight: h } = image;
  const cut = Math.min(w, h);
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = side;
  const ctx = canvas.getContext('2d');
  if (!ctx || cut === 0) throw new Error('canvas');
  // Kleine Pixelbilder bleiben scharf.
  ctx.imageSmoothingEnabled = cut > side;
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(image, (w - cut) / 2, (h - cut) / 2, cut, cut, 0, 0, side, side);
  return canvas.toDataURL('image/png').replace(/^data:image\/png;base64,/, '');
}
