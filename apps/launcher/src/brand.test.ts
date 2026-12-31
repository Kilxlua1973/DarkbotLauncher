// Prüft, dass Oberfläche, Rust-Kern, Tauri-Konfiguration und Logo zusammenpassen.
import { describe, expect, it } from 'vitest';
import { APP_ID, APP_NAME, LEGAL_NOTICE_DE } from './brand';
import { readRepoFile as read } from './test/repo';

describe('Branding ist überall gleich', () => {
  it('wie in brand.rs', () => {
    const rs = read('crates/dbl-core/src/brand.rs');
    expect(rs).toContain(`APP_NAME: &str = "${APP_NAME}"`);
    expect(rs).toContain(`APP_ID: &str = "${APP_ID}"`);
    expect(rs.replace(/\s+/g, ' ')).toContain(`"${LEGAL_NOTICE_DE}"`);
  });

  it('wie in tauri.conf.json', () => {
    const conf = JSON.parse(read('apps/launcher/src-tauri/tauri.conf.json'));
    expect(conf.productName).toBe(APP_NAME);
    expect(conf.identifier).toBe(APP_ID);
    expect(conf.app.windows[0].title).toBe(APP_NAME);
  });

  it('Das Fenster öffnet mittig und passt auf kleine Bildschirme', () => {
    const [win] = JSON.parse(read('apps/launcher/src-tauri/tauri.conf.json')).app.windows;
    // 80: Platz für die Titelleiste, die Tauri nur unter Windows mitrechnet.
    expect(win).toMatchObject({ center: true, preventOverflow: { width: 0, height: 80 } });
  });

  it('Favicon ist exakt das Logo', () => {
    expect(read('apps/launcher/public/favicon.svg')).toBe(read('branding/logo.svg'));
  });
});
