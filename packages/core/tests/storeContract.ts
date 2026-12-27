import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { DocumentVersion, WritingDocument } from '../src/document.ts';
import { ConflictError, type DocumentStore } from '../src/storage.ts';

const doc = (change: Partial<WritingDocument> = {}): WritingDocument => ({
  id: 'a',
  title: 'Şiir',
  content: { html: '<p>İlk</p>' },
  meta: { authors: ['Ayşe'], event_year: 1950 },
  revision: 1,
  createdAt: 1,
  updatedAt: 1,
  deletedAt: null,
  ...change,
});

const version = (id: string, savedAt: number, documentId = 'a'): DocumentVersion => ({
  id,
  documentId,
  title: 'Şiir',
  content: { markdown: id },
  meta: {},
  savedAt,
});

/** Every `DocumentStore` must pass this. */
export function testStore(name: string, createStore: () => DocumentStore): void {
  test(`${name}: stores and replaces documents`, async () => {
    const store = createStore();
    assert.equal(await store.get('a'), undefined);
    await store.put(doc());
    assert.deepEqual(await store.get('a'), doc());
    const next = doc({ revision: 2, content: { markdown: 'iki' }, deletedAt: 5 });
    await store.put(next);
    assert.deepEqual(await store.list(), [next]);
  });

  test(`${name}: rejects stale writes and writes nothing`, async () => {
    const store = createStore();
    await store.put(doc());
    await store.put(doc({ revision: 2 }));
    await assert.rejects(store.put(doc({ revision: 2, title: 'x' }), version('v', 1)), ConflictError);
    assert.deepEqual(await store.get('a'), doc({ revision: 2 }));
    assert.deepEqual(await store.versions('a'), []);
  });

  test(`${name}: keeps versions per document`, async () => {
    const store = createStore();
    await store.put(doc(), version('1', 1));
    await store.addVersions([version('3', 3), version('2', 2), version('4', 4, 'b')]);
    await store.addVersions([version('3', 3)]);
    assert.deepEqual((await store.versions('a')).map(({ id }) => id), ['3', '2', '1']);
    await store.deleteVersions(['2']);
    await store.purge('a');
    assert.deepEqual(await store.versions('a'), []);
    assert.deepEqual(await store.list(), []);
    assert.equal((await store.versions('b')).length, 1);
  });
}
