import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fromArticle, splitReferences, toArticle } from '../src/article.ts';
import { parseBackup } from '../src/backup.ts';
import { DocumentLibrary } from '../src/library.ts';
import { MemoryStore } from '../src/memoryStore.ts';
import { DocumentSession } from '../src/session.ts';
import { compareTurkish, toTurkishLower } from '../src/turkish.ts';
import { testStore } from './storeContract.ts';

testStore('MemoryStore', () => new MemoryStore());

function setup() {
  let now = 1000;
  const store = new MemoryStore();
  const library = new DocumentLibrary(store, { interval: 100, keep: 3 }, () => now);
  return { store, library, tick: (ms: number) => (now += ms) };
}

test('adds versions by interval, on request, and only for changed text', async () => {
  const { library, tick } = setup();
  let doc = await library.create({ content: { html: '0' } });
  const count = async () => (await library.versions(doc.id)).length;
  tick(1);
  doc = await library.save(doc, { content: { html: '1' } });
  assert.equal(await count(), 1);
  doc = await library.save(doc, {}, true);
  assert.equal(await count(), 2);
  doc = await library.save(doc, {}, true);
  assert.equal(await count(), 2);
  for (const html of ['2', '3', '4']) {
    tick(100);
    doc = await library.save(doc, { content: { html } });
  }
  assert.deepEqual((await library.versions(doc.id)).map((v) => v.content.html), ['4', '3', '2']);
});

test('keeps both texts when a document changed elsewhere', async () => {
  const { library } = setup();
  const doc = await library.create({ title: 'A' });
  await library.save(doc, { content: { html: 'other tab' } });
  const mine = await library.save(doc, { content: { html: 'mine' } });
  assert.notEqual(mine.id, doc.id);
  assert.deepEqual(
    (await library.list()).map((item) => item.content.html).sort(),
    ['mine', 'other tab']
  );
});

test('moves documents to the trash and back', async () => {
  const { library } = setup();
  const { id } = await library.create();
  await library.moveToTrash(id);
  assert.equal(await library.open(id), undefined);
  assert.equal((await library.trash()).length, 1);
  await library.restoreFromTrash(id);
  assert.equal((await library.open(id))?.id, id);
});

test('merges backups without losing text', async () => {
  const source = setup();
  const target = setup();
  let doc = await source.library.create({ content: { html: 'old' } });
  const first = parseBackup(JSON.stringify(await source.library.exportBackup()));
  assert.deepEqual(await target.library.importBackup(first), { added: 1, updated: 0, unchanged: 0 });
  source.tick(500);
  doc = await source.library.save(doc, { content: { html: 'new' } }, true);
  const second = await source.library.exportBackup();
  assert.equal((await target.library.importBackup(second)).updated, 1);
  assert.equal((await target.library.open(doc.id))?.content.html, 'new');
  assert.equal((await target.library.importBackup(first)).unchanged, 1);
  assert.equal((await target.library.open(doc.id))?.content.html, 'new');
  assert.ok((await target.library.versions(doc.id)).some((v) => v.content.html === 'old'));
  assert.throws(() => parseBackup('{"format":"hurriyet-backup","version":1,"documents":[{}],"versions":[]}'));
});

test('merges formatting that Markdown cannot show', async () => {
  const mac = setup();
  const doc = await mac.library.create({ content: { markdown: 'a' } });
  const backup = await mac.library.exportBackup();
  await mac.library.moveToTrash(doc.id);
  backup.documents[0] = {
    ...doc,
    content: { html: '<p><u>a</u></p>', markdown: 'a' },
    updatedAt: doc.updatedAt + 1,
  };
  assert.equal((await mac.library.importBackup(backup)).updated, 1);
  assert.equal((await mac.library.trash())[0].content.html, '<p><u>a</u></p>');
});

test('purges only what is still in the trash and keeps text typed elsewhere', async () => {
  const { library } = setup();
  const doc = await library.create({ title: 'T' });
  await library.purge(doc.id);
  assert.ok(await library.open(doc.id));
  await library.moveToTrash(doc.id);
  await library.purge(doc.id);
  const copy = await library.save(doc, { content: { html: 'yeni' } });
  assert.notEqual(copy.id, doc.id);
  assert.equal(await library.open(doc.id), undefined);
});

test('sessions save in order and retry failed changes', async () => {
  const { store, library } = setup();
  const doc = await library.create();
  const states: string[] = [];
  const session = new DocumentSession(library, doc, (state) => states.push(state));
  void session.save({ content: { html: '1' } });
  void session.save({ content: { html: '2' } });
  assert.ok(await session.save({ title: 'T' }));
  assert.equal((await library.open(doc.id))?.content.html, '2');
  assert.equal((await library.list()).length, 1);

  const put = store.put;
  store.put = () => Promise.reject(new Error('full'));
  assert.equal(await session.save({ content: { html: '3' } }), false);
  store.put = put;
  assert.ok(await session.save());
  assert.equal((await library.open(doc.id))?.content.html, '3');
  assert.equal(states.at(-1), 'saved');
});

test('converts articles both ways', () => {
  const raw = toArticle(
    'Işık "ve" gölge',
    '## Giriş\n\n![a](data:image/png;base64,AAA=)\n\n## Kaynakça\n\nA, B. (2000). *C*. D.\n\nE, F. (2001). *G*. H.\n\n## Ek\n\nson\n',
    { subtitle: 'alt' },
    '2026-01-01'
  );
  assert.equal(raw.fileName, 'isik-ve-golge.md');
  assert.equal(raw.images[0].dataUrl, 'data:image/png;base64,AAA=');
  assert.match(raw.text, /!\[a\]\(\/images\/isik-ve-golge-1\.png\)/);
  const back = fromArticle(raw.text, 'x');
  assert.equal(back.title, 'Işık "ve" gölge');
  assert.equal(back.meta.subtitle, 'alt');
  assert.equal(splitReferences(back.markdown).references.length, 2);
});

test('reads reference lists without blank lines and ignores paths in slugs', () => {
  const list = '## Kaynakça\n\n- A, B. (2000). *C*.\n  Devam.\n- E, F. (2001). *G*.\n1. H, I. (2002). *J*.';
  assert.deepEqual(splitReferences(list).references, [
    'A, B. (2000). *C*. Devam.',
    'E, F. (2001). *G*.',
    'H, I. (2002). *J*.',
  ]);
  assert.equal(toArticle('T', 'a', { slug: '../../x/y' }, '2026-01-01').fileName, 'xy.md');
});

test('follows Turkish casing and order without Intl', () => {
  assert.equal(toTurkishLower('IĞDIR İZMİR'), 'ığdır izmir');
  const names = ['Çelik', 'Cem', 'Sun', 'Şen', 'Işık', 'İnce', 'Hayek', 'Ünal', 'Usta', 'Öz', 'Ok'];
  const { compare } = new Intl.Collator('tr');
  assert.deepEqual([...names].sort(compareTurkish), [...names].sort(compare));
});

test('keeps footnotes, looks and notes out of the references', () => {
  const markdown =
    'Bir <span data-note="bul">iki <span style="color:#ff0000">üç</span></span>.[^1]\n\n' +
    '## Kaynakça<!--text-align:center-->\n\nHayek, F. A. (1944). *Yol*.<!--text-align:justify-->\n\n[^1]: Not.\n';
  const { body, references } = splitReferences(markdown);
  assert.deepEqual(references, ['Hayek, F. A. (1944). *Yol*.']);
  assert.ok(body.trimEnd().endsWith('[^1]: Not.'));
  const { text } = toArticle('T', markdown, {}, '2026-01-01');
  assert.ok(text.includes('Bir iki <span style="color:#ff0000">üç</span>.[^1]'));
});
