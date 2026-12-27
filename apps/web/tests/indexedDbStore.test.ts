import 'fake-indexeddb/auto';
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { openDB } from 'idb';
import { testStore } from '../../../packages/core/tests/storeContract.ts';
import { IndexedDbStore } from '../src/storage/indexedDbStore.ts';

let count = 0;
testStore('IndexedDbStore', () => new IndexedDbStore(`test-${count++}`));

test('IndexedDbStore: keeps drafts and history of older versions', async () => {
  const v1 = await openDB('old-1', 1, {
    upgrade(db) {
      db.createObjectStore('drafts');
      db.createObjectStore('versions', { keyPath: 'id', autoIncrement: true });
    },
  });
  await v1.put('drafts', { title: 'Tek', content: '<p>1</p>' }, 'current');
  await v1.add('versions', { title: 'Tek', content: '<p>0</p>', savedAt: 5 });
  v1.close();
  const first = new IndexedDbStore('old-1');
  assert.deepEqual((await first.get('current'))?.content, { html: '<p>1</p>' });
  assert.equal((await first.versions('current'))[0].savedAt, 5);

  const v2 = await openDB('old-2', 2, {
    upgrade(db) {
      db.createObjectStore('drafts');
      db.createObjectStore('versions', { keyPath: 'id', autoIncrement: true });
    },
  });
  const meta = { authors: ['Ayşe'] };
  await v2.put('drafts', { id: 'a', title: 'A', content: '<p>a</p>', updatedAt: 9, meta }, 'a');
  await v2.add('versions', { draftId: 'a', title: 'A', content: '<p>a0</p>', savedAt: 8 });
  v2.close();
  const second = new IndexedDbStore('old-2');
  const [document] = await second.list();
  assert.deepEqual(document.meta, meta);
  assert.equal(document.updatedAt, 9);
  assert.deepEqual((await second.versions('a'))[0].content, { html: '<p>a0</p>' });
});
