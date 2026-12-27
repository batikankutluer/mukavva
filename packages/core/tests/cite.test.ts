import assert from 'node:assert/strict';
import { test } from 'node:test';
import { lintApa } from '../src/apa.ts';
import { citeReferences, citeSource, type CitationStyle, type Source } from '../src/cite.ts';

const cite = (source: Source, style: CitationStyle = {}, present: string[] = []) =>
  citeSource(source, style, present);

const BOOK: Source = {
  kind: 'book',
  fields: { authors: 'Friedrich August Hayek', year: '1944', title: 'Kölelik yolu', publisher: 'Liberte' },
};
const ARTICLE: Source = {
  kind: 'article',
  fields: {
    authors: 'Hasan Asar; Çelikten, Mustafa; İrem Öz',
    year: '2021',
    title: 'Okul sorunları',
    journal: 'Eğitim Dergisi',
    volume: '4',
    issue: '1',
    pages: '10-20',
    url: 'doi:10.1234/abc',
  },
};
const SOURCES: Source[] = [
  BOOK,
  ARTICLE,
  { kind: 'web', group: true, fields: { authors: 'Merkez Bankası', year: '2023', date: '5 Mayıs', title: 'Enflasyon raporu', site: 'TCMB', url: 'https://example.org/a' } },
  { kind: 'chapter', fields: { authors: 'Ayşe Kaya', year: '2010', title: 'Para düzeni', editors: 'Ali Ak; Can Su', book: 'İktisat yazıları', pages: '5-9', publisher: 'İletişim' } },
  { kind: 'thesis', fields: { authors: 'Ludwig von Mises', year: '2001', title: 'Takas', publisher: 'Ankara Üniversitesi', degree: 'Doktora tezi' } },
];

test('writes references and citations', () => {
  const book = cite(BOOK, { pages: '12' });
  assert.equal(book.reference, 'Hayek, F. A. (1944). *Kölelik yolu*. Liberte.');
  assert.equal(book.citation, '(Hayek, 1944, s. 12)');
  assert.equal(cite(BOOK, { pages: '12-15', narrative: true }).citation, 'Hayek (1944, ss. 12–15)');
  const article = cite(ARTICLE);
  assert.equal(
    article.reference,
    'Asar, H., Çelikten, M., & Öz, İ. (2021). Okul sorunları. *Eğitim Dergisi*, *4*(1), 10–20. https://doi.org/10.1234/abc'
  );
  assert.equal(article.citation, '(Asar vd., 2021)');
  assert.equal(cite(SOURCES[4]).citation, '(von Mises, 2001)');
  assert.match(cite(SOURCES[3]).reference, /A\. Ak & C\. Su \(Eds\.\), \*İktisat yazıları\* içinde \(ss\. 5–9\)\. İletişim\.$/);
});

test('passes its own linter for every kind of source', () => {
  for (const source of SOURCES) {
    for (const narrative of [false, true]) {
      const { citation, reference, missing } = cite(source, { narrative, pages: '3' });
      assert.deepEqual(missing, []);
      assert.deepEqual(lintApa({ body: `Metin. ${citation} yazdı.`, references: [reference] }), [], reference);
    }
  }
});

test('finds the place in the list, known sources and missing fields', () => {
  const present = ['Çelik, A. (2000). *A*. B.', 'Mises, L. (1949). *İnsan eylemi*. Liberte.'];
  assert.equal(cite(BOOK, {}, present).position, 1);
  const known = [...present, cite(BOOK).reference];
  assert.ok(cite(BOOK, {}, known).known);
  const other = { ...BOOK, fields: { ...BOOK.fields, title: 'Başka' } };
  assert.match(cite(other, {}, known).hint, /1944a/);
  assert.deepEqual(cite({ kind: 'article', fields: { title: 'x' } }).missing, ['authors', 'journal']);
  assert.equal(citeReferences(known, { pages: '5' })[2].citation, '(Hayek, 1944, s. 5)');
});
