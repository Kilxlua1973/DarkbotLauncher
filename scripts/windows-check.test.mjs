// Läuft überall mit `pnpm test`; den Rest des Skripts prüft nur ein echtes Windows.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { imports, missingOnFreshWindows } from './windows-check.mjs';

/** Kleinste exe mit einer Import-Tabelle: ein Abschnitt, Adresse im Speicher 0x1000, in der Datei 0x200. */
function exe(names, magic = 0x20b) {
  const b = Buffer.alloc(0x600);
  const pe = 0x40;
  b.writeUInt32LE(pe, 0x3c);
  b.writeUInt16LE(1, pe + 6); // ein Abschnitt
  b.writeUInt16LE(0xf0, pe + 20); // Größe des optionalen Kopfs
  b.writeUInt16LE(magic, pe + 24);
  b.writeUInt32LE(0x1000, pe + 24 + (magic === 0x20b ? 120 : 104));
  const section = pe + 24 + 0xf0;
  b.writeUInt32LE(0x1000, section + 12);
  b.writeUInt32LE(0x400, section + 16);
  b.writeUInt32LE(0x200, section + 20);
  names.forEach((name, i) => {
    b.writeUInt32LE(0x1200 + i * 32, 0x200 + i * 20 + 12);
    b.write(`${name}\0`, 0x400 + i * 32, 'latin1');
  });
  return b;
}

test('liest die Namen der DLLs, 64 und 32 Bit', () => {
  const names = ['KERNEL32.dll', 'VCRUNTIME140.dll', 'api-ms-win-crt-heap-l1-1-0.dll'];
  assert.deepEqual(imports(exe(names)), names);
  assert.deepEqual(imports(exe(names, 0x10b)), names);
  assert.throws(() => imports(Buffer.alloc(0x100)));
});

test('nur die Visual-C++-Laufzeit fehlt auf einem frischen Windows', () => {
  const dlls = ['KERNEL32.dll', 'VCRUNTIME140.dll', 'VCRUNTIME140_1.dll', 'MSVCP140.dll', 'api-ms-win-crt-heap-l1-1-0.dll', 'WebView2Loader.dll'];
  assert.deepEqual(missingOnFreshWindows(dlls), ['VCRUNTIME140.dll', 'VCRUNTIME140_1.dll', 'MSVCP140.dll']);
});
