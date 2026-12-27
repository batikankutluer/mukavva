import assert from 'node:assert/strict';
import { test } from 'node:test';
import { extractDoi, lintApa, titlesMatch } from '../src/apa.ts';

const HAYEK = 'Hayek, F. A. (1944). *The road to serfdom*. Routledge.';
const PAIR = 'Mirowski, P., & Plehwe, D. (Eds.). (2009). *The road from Mont Pèlerin*. Harvard University Press.';
const TRIO = 'Asar, H., Çelikten, M., & Öz, B. (2021). Okul sorunları. *Eğitim Dergisi*, *4*(1), 10–20.';
const GROUP = 'Kültür ve Turizm Bakanlığı. (2019). *Yıllık rapor*.';

const rules = (body: string, references: string[], ignore: string[] = []) =>
  lintApa({ body, references, ignore }).map((issue) => issue.rule);

const clean = (body: string, references: string[]) =>
  assert.deepEqual(lintApa({ body, references }), []);

test('accepts correct citations', () => {
  clean('Metin (Hayek, 1944).', [HAYEK]);
  clean("Hayek'e (1944) göre.", [HAYEK]);
  clean('Friedrich A. Hayek (1944, s. 5) yazdı.', [HAYEK]);
  clean('Metin (bkz. Hayek, 1944, s. 12; Mirowski & Plehwe, 2009).', [HAYEK, PAIR]);
  clean("Mirowski ve Plehwe'nin (2009) derlemesi.", [PAIR]);
  clean('Metin (Asar vd., 2021). Asar vd. (2021) buldu.', [TRIO]);
  clean('Metin (Marx, 1867, aktaran Hayek, 1944).', [HAYEK]);
  clean('Metin (Kültür ve Turizm Bakanlığı, 2019).', [GROUP]);
  clean('Metin (Kültür ve Turizm Bakanlığı [KTB], 2019). Sonra (KTB, 2019).', [GROUP]);
  clean('Metin (Locke, 1689/1988).', [
    'Locke, J. (1988). *Two treatises of government* (P. Laslett, Ed.). Cambridge University Press. (Original work published 1689)',
  ]);
});

test('ignores parentheses that are not citations', () => {
  clean(
    'Hayek (1899–1992) yazdı (Hayek, 1944). Kore Savaşı (1950), kuruluş (1950) ve (14 Mayıs, 1950), `(Kod, 1999)`, (Mayıs, 1950).',
    [HAYEK]
  );
  assert.deepEqual(rules('(Ankara, 1950) (Hayek, 1944)', [HAYEK]), ['kaynakcada-yok']);
  assert.deepEqual(rules('(Ankara, 1950) (Hayek, 1944)', [HAYEK], ['(Ankara, 1950)']), []);
});

test('matches citations with the reference list', () => {
  assert.deepEqual(rules('(Hayek, 1944; Friedman, 1962)', [HAYEK]), ['kaynakcada-yok']);
  assert.deepEqual(rules('(Hayek, 1945)', [HAYEK]), ['yil-uyusmuyor']);
  assert.deepEqual(rules('Metin.', [HAYEK]), ['atifsiz-kaynak']);
  assert.deepEqual(rules('(Hayak, 1944)', [HAYEK]), ['kaynakcada-yok']);
  assert.deepEqual(rules('(Hayek 1944)', [HAYEK]), ['atif-bicimi']);
  const [issue] = lintApa({ body: 'Friedman (1962) yazdı (Hayek, 1944).', references: [HAYEK] });
  assert.equal(issue.severity, 'warning');
});

test('enforces & and vd.', () => {
  assert.deepEqual(rules('(Mirowski ve Plehwe, 2009)', [PAIR]), ['ve-isareti']);
  assert.deepEqual(rules('Mirowski & Plehwe (2009) yazdı.', [PAIR]), ['ve-isareti']);
  assert.deepEqual(rules('(Mirowski, 2009)', [PAIR]), ['yazar-sayisi']);
  assert.deepEqual(rules('(Mirowski vd., 2009)', [PAIR]), ['yazar-sayisi']);
  assert.deepEqual(rules('(Asar, Çelikten & Öz, 2021)', [TRIO]), ['yazar-sayisi']);
  assert.deepEqual(rules('(Asar et al., 2021)', [TRIO]), ['vd-kisaltmasi']);
});

test('checks reference format', () => {
  const check = (reference: string, citation: string) => rules(citation, [reference]);
  assert.deepEqual(check('Hayek, Friedrich A. (1944). *Yol*. Routledge.', '(Hayek, 1944)'), ['kaynak-bicimi']);
  assert.deepEqual(check('Hayek, F.A. (1944). *Yol*. Routledge.', '(Hayek, 1944)'), ['kaynak-bicimi']);
  assert.deepEqual(check('Hayek, F. A. (1944) *Yol*. Routledge.', '(Hayek, 1944)'), ['kaynak-bicimi']);
  assert.deepEqual(check('Mirowski, P. ve Plehwe, D. (2009). *Yol*. HUP.', '(Mirowski & Plehwe, 2009)'), ['kaynak-bicimi']);
  assert.deepEqual(check('Hayek, F. A. (1944). *Yol*. Routledge', '(Hayek, 1944)'), ['kaynak-sonu']);
  assert.deepEqual(check('Hayek, F. A. (1944). Yol. Routledge.', '(Hayek, 1944)'), ['italik']);
  assert.deepEqual(check('Hayek, F. A. (1944). *The Road to Serfdom*. Routledge.', '(Hayek, 1944)'), ['baslik-harfleri']);
  assert.ok(check('Hayek, F. A. 1944. *Yol*. Routledge.', '(Hayek, 1944)').includes('kaynak-bicimi'));
});

test('checks DOI format', () => {
  const ref = (doi: string) => `Hayek, F. A. (1945). Bilgi. *AER*, *35*(4), 519–530. ${doi}`;
  clean('(Hayek, 1945)', [ref('https://doi.org/10.1234/abc-12')]);
  for (const bad of ['doi:10.1234/abc', 'http://dx.doi.org/10.1234/abc', '10.1234/abc']) {
    assert.deepEqual(rules('(Hayek, 1945)', [ref(bad)]), ['doi-bicimi']);
  }
  assert.equal(extractDoi(ref('https://doi.org/10.1234/abc_1')), '10.1234/abc_1');
});

test('checks order with the Turkish alphabet', () => {
  const book = (name: string, year = '2000') => `${name}, A. (${year}). *Kitap*. Yayınevi.`;
  const body = '(Çelik, 2000; Cem, 2000; Şen, 2000; Sun, 2000)';
  clean(body, ['Cem', 'Çelik', 'Sun', 'Şen'].map((name) => book(name)));
  assert.deepEqual(rules(body, ['Çelik', 'Cem', 'Sun', 'Şen'].map((name) => book(name))), ['alfabetik-sira']);
  assert.deepEqual(rules('(Cem, 2000)', [book('Cem'), book('Cem')]).filter((r) => r === 'ayni-yil'), ['ayni-yil']);
  clean('(Cem, 2000a, 2000b)', [book('Cem', '2000a'), book('Cem', '2000b')]);
});

test('asks for page numbers on direct quotes', () => {
  const quote = '“bu en az beş sözcüklük bir alıntıdır”';
  assert.deepEqual(rules(`${quote} (Hayek, 1944).`, [HAYEK]), ['sayfa-numarasi']);
  assert.deepEqual(rules(`Hayek (1944) der ki ${quote}.`, [HAYEK]), ['sayfa-numarasi']);
  clean(`${quote} (Hayek, 1944, s. 9).`, [HAYEK]);
  clean(`Hayek (1944) der ki ${quote} (s. 9).`, [HAYEK]);
});

test('compares DOI titles', () => {
  assert.ok(titlesMatch('The Use of Knowledge in Society', 'The use of knowledge in society'));
  assert.ok(!titlesMatch('Deep learning', 'The use of knowledge in society'));
});
