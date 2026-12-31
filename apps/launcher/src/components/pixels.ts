/** Nebeneinander liegende gleiche Pixel werden ein Rechteck. */
export const pixelPath = (rows: readonly string[], pixel = '#'): string =>
  rows
    .flatMap((row, y) => {
      const out: string[] = [];
      for (let x = 0; x < row.length; x += 1) {
        if (row[x] !== pixel) continue;
        const from = x;
        while (row[x + 1] === pixel) x += 1;
        const width = x + 1 - from;
        out.push(`M${from} ${y}h${width}v1h-${width}z`);
      }
      return out;
    })
    .join('');
