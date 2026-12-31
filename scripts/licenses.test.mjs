import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ownTexts, pick, render, standardText } from './licenses.mjs';

test('choice between licenses, several at once, unknown ones stop', () => {
  assert.deepEqual(pick('Apache-2.0 OR MIT'), ['MIT']);
  assert.deepEqual(pick('Apache-2.0 / MIT'), ['MIT']);
  assert.deepEqual(pick('Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT'), ['MIT']);
  assert.deepEqual(pick('ISC AND (Apache-2.0 OR ISC) AND BSD-3-Clause'), ['ISC', 'BSD-3-Clause']);
  assert.deepEqual(pick('(MIT OR Apache-2.0) AND Unicode-3.0'), ['MIT', 'Unicode-3.0']);
  assert.deepEqual(pick('MIT OR GPL-3.0-only'), ['MIT']);
  for (const bad of ['GPL-3.0-only', 'MIT AND GPL-3.0-only', 'AGPL-3.0', '', undefined]) assert.throws(() => pick(bad), /nicht freigegeben/, bad);
});

test('texts: only what applies, otherwise the usual text with the authors', () => {
  const apache = 'Apache License\n   Version 2.0, January 2004\n…';
  assert.deepEqual(ownTexts([apache, 'Copyright (c) A', ' \n'], ['MIT']), ['Copyright (c) A']);
  assert.deepEqual(ownTexts([apache], ['Apache-2.0', 'MIT']), [apache]);
  const text = standardText({ name: 'x', authors: ['Ann <ann@example.org>', 'Bo (https://example.org)'] }, 'MIT', []);
  assert.match(text, /Copyright \(c\) Ann, Bo\n/);
  assert.match(standardText({ name: 'x', authors: [] }, 'BSD-3-Clause', []), /^Copyright \(c\) the x authors\./);
  assert.equal(standardText({ name: 'x', authors: [] }, 'MPL-2.0', [{ chosen: ['MPL-2.0'], texts: ['MPL'] }]), 'MPL');
  assert.throws(() => standardText({ name: 'x', authors: [] }, 'MPL-2.0', []), /kein Text/);
});

test('the same text appears once and names everything it covers', () => {
  const out = render([
    { name: 'b', version: '2', license: 'MIT', texts: ['Same  text\r\n\r\n\r\n\r\nend '] },
    { name: 'a', version: '1', license: 'MIT OR Zlib', texts: ['same text\n\nend', 'Other'] },
  ]);
  assert.equal(out.match(/same\s+text/gi).length, 1);
  assert.match(out, /a 1 \(MIT OR Zlib\)\nb 2 \(MIT\)\n─+\nSame  text\n\nend\n/);
  assert.match(out, /═\na 1 \(MIT OR Zlib\)\n─+\nOther\n/);
});
