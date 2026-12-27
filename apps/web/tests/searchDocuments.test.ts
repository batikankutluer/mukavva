import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Content, WritingDocument } from '@hurriyet/core/document';
import { searchDocuments } from '../src/lib/searchDocuments.ts';

const make = (id: string, title: string, content: Content): WritingDocument => ({
  id,
  title,
  content,
  meta: {},
  revision: 1,
  createdAt: 0,
  updatedAt: 0,
  deletedAt: null,
});

const documents = [
  make('a', 'İktisat', { html: '<p>Ser<b>best</b> piyasa</p><img src="data:image/png;base64,QUJD">' }),
  make('b', 'ISLAHAT', { markdown: '**Vergi** &amp; bütçe ![Harita](data:image/png;base64,QUJD)' }),
];
const find = (query: string) => searchDocuments(documents, query).map(({ id }) => id);

test('search follows Turkish letters', () => {
  assert.deepEqual(find('iktisat'), ['a']);
  assert.deepEqual(find('ıslahat'), ['b']);
});

test('search reads the text, not the markup or images', () => {
  assert.deepEqual(find('serbest'), ['a']);
  assert.deepEqual(find('vergi & bütçe'), ['b']);
  assert.deepEqual(find('harita'), ['b']);
  assert.deepEqual(find('qujd'), []);
  assert.deepEqual(find('img'), []);
});

test('an image description cannot hide the text around it', () => {
  const html = '<p>önce</p><img src="a.png" alt="1 < 2 > 0"><p>sonra</p>';
  for (const query of ['önce', '1 < 2 > 0', 'sonra']) {
    assert.equal(searchDocuments([make('c', '', { html })], query).length, 1, query);
  }
});

test('an empty search keeps every document', () => {
  assert.deepEqual(find(' '), ['a', 'b']);
});
