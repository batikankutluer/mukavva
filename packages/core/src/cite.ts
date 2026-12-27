import { compareReferences, extractDoi, parseReferences, type Reference } from './apa.ts';

/** Builds citations and references in APA 7 from the fields of a form. */
export type SourceKind = 'book' | 'article' | 'web' | 'chapter' | 'thesis';

export type SourceField =
  | 'authors'
  | 'year'
  | 'title'
  | 'publisher'
  | 'journal'
  | 'volume'
  | 'issue'
  | 'pages'
  | 'site'
  | 'date'
  | 'editors'
  | 'book'
  | 'degree'
  | 'url';

export interface Source {
  kind: SourceKind;
  /** The author is an institution, whose name is not turned around. */
  group?: boolean;
  fields: Partial<Record<SourceField, string>>;
}

export interface CitationStyle {
  /** The cited pages. */
  pages?: string;
  /** `Hayek (1944)` as part of the sentence instead of `(Hayek, 1944)`. */
  narrative?: boolean;
}

export interface CitedSource {
  /** Empty if the source has no author or title yet. */
  citation: string;
  reference: string;
  /** Index among the present references it belongs in front of. */
  position: number;
  /** The reference is in the list already. */
  known: boolean;
  /** Fields that are still needed. */
  missing: SourceField[];
  /** What to look at although the source is complete. */
  hint: string;
}

const REQUIRED: Record<SourceKind, SourceField[]> = {
  book: ['authors', 'title', 'publisher'],
  article: ['authors', 'title', 'journal'],
  web: ['authors', 'title', 'url'],
  chapter: ['authors', 'title', 'editors', 'book', 'publisher'],
  thesis: ['authors', 'title', 'publisher'],
};

const PARTICLE = /^(?:van|von|de|der|den|del|di|da|la|le|bin|ibn|el|al|ten|ter)$/;

function upper(letter: string): string {
  return letter === 'i' ? 'İ' : letter === 'ı' ? 'I' : letter.toUpperCase();
}

function initials(names: string): string {
  return names
    .split(/\s+/)
    .filter(Boolean)
    .map((name) =>
      name
        .split('-')
        .filter(Boolean)
        .map((part) => `${upper([...part][0])}.`)
        .join('-')
    )
    .join(' ')
    .replace(/\.\./g, '.');
}

interface Person {
  surname: string;
  initials: string;
}

/** Reads `Friedrich A. Hayek` and `Hayek, F. A.`; people end at a semicolon. */
function people(text: string): Person[] {
  return text
    .split(/[;\n]|\s&\s|\sve\s/)
    .map((name) => name.trim().replace(/,$/, ''))
    .filter(Boolean)
    .map((name) => {
      const [surname, given] = name.split(/,\s*/, 2);
      // `F.A.` are two initials.
      if (given !== undefined) return { surname, initials: initials(given.replace(/\.(?=\p{L})/gu, '. ')) };
      const words = name.replace(/\.(?=\p{L})/gu, '. ').split(/\s+/);
      let start = words.length - 1;
      while (start > 1 && PARTICLE.test(words[start - 1])) start--;
      return {
        surname: words.slice(start).join(' '),
        initials: initials(words.slice(0, start).join(' ')),
      };
    });
}

const surnameFirst = ({ surname, initials: given }: Person) =>
  given ? `${surname}, ${given}` : surname;
const surnameLast = ({ surname, initials: given }: Person) =>
  given ? `${given} ${surname}` : surname;

function list(names: string[]): string {
  if (names.length < 2) return names.join('');
  // More than twenty authors are cut in the middle.
  if (names.length > 20) return `${names.slice(0, 19).join(', ')}, . . . ${names.at(-1)}`;
  return `${names.slice(0, -1).join(', ')}, & ${names.at(-1)}`;
}

const range = (pages: string) => pages.trim().replace(/\s*[-–—]\s*/g, '–');
const sentence = (text: string) => (/[.?!]$/.test(text) ? text : `${text}.`);

function address(text: string): string {
  const doi = extractDoi(text);
  return doi ? `https://doi.org/${doi}` : text.replace(/\.$/, '');
}

function inText(names: string[], year: string, { pages = '', narrative = false }: CitationStyle) {
  const and = narrative ? 've' : '&';
  const who =
    names.length > 2 ? `${names[0]} vd.` : names.length === 2 ? names.join(` ${and} `) : names[0];
  const place = range(pages);
  const locator = !place ? '' : /^\p{L}/u.test(place) ? place : `${/[–,]/.test(place) ? 'ss' : 's'}. ${place}`;
  const rest = [year, locator].filter(Boolean).join(', ');
  return narrative ? `${who} (${rest})` : `(${who}, ${rest})`;
}

function identity(reference: Reference): string {
  return reference.plain.replace(/[\s.]+/g, ' ').toLowerCase();
}

export function citeSource(source: Source, style: CitationStyle, present: string[]): CitedSource {
  const field = (name: SourceField) =>
    (source.fields[name] ?? '').replace(/[*<>]/g, '').replace(/\s+/g, ' ').trim();
  const missing = REQUIRED[source.kind].filter((name) => !field(name));
  const year = field('year') || 't.y.';
  const authors = source.group
    ? [{ surname: field('authors').replace(/\.$/, ''), initials: '' }]
    : people(field('authors'));
  if (!authors[0]?.surname || !field('title')) {
    return { citation: '', reference: '', position: present.length, known: false, missing, hint: '' };
  }

  const title = field('title').replace(/\.$/, '');
  const link = field('url') ? ` ${address(field('url'))}` : '';
  const publisher = field('publisher') ? ` ${sentence(field('publisher'))}` : '';
  const date = source.kind === 'web' && field('date') && field('year') ? `${year}, ${field('date')}` : year;
  const start = `${sentence(list(authors.map(surnameFirst)))} (${date}).`;
  let rest = '';
  if (source.kind === 'book') rest = `*${title}*.${publisher}`;
  if (source.kind === 'web') {
    // The site is left out where it is the author as well.
    const site = field('site') && field('site') !== authors[0].surname ? ` ${sentence(field('site'))}` : '';
    rest = `*${title}*.${site}`;
  }
  if (source.kind === 'article') {
    const issue = field('issue') ? `(${field('issue')})` : '';
    const volume = field('volume') ? `, *${field('volume')}*${issue}` : issue && `, ${issue}`;
    const pages = field('pages') ? `, ${range(field('pages'))}` : '';
    rest = `${sentence(title)} *${field('journal')}*${volume}${pages}.`;
  }
  if (source.kind === 'chapter') {
    const editors = people(field('editors'));
    const names =
      editors.length === 2 ? editors.map(surnameLast).join(' & ') : list(editors.map(surnameLast));
    const pages = field('pages') ? ` (ss. ${range(field('pages'))})` : '';
    rest = `${sentence(title)} ${names} (${editors.length > 1 ? 'Eds' : 'Ed'}.), *${field('book')}* içinde${pages}.${publisher}`;
  }
  if (source.kind === 'thesis') {
    const degree = field('degree') || 'Yüksek lisans tezi';
    rest = `*${title}* [${[degree, field('publisher')].filter(Boolean).join(', ')}].`;
  }
  const reference = `${start} ${rest.replace(/([?!])\*\./, '$1*')}${link}`;

  const others = parseReferences(present);
  const [own] = parseReferences([reference]);
  const known = others.some((other) => identity(other) === identity(own));
  const after = others.findIndex((other) => compareReferences(other, own) > 0);
  const twin =
    !known &&
    others.some(
      (other) => other.year === own.year && other.sortKey.join('|') === own.sortKey.join('|')
    );
  return {
    citation: inText(
      authors.map(({ surname }) => surname),
      year,
      style
    ),
    reference,
    position: after === -1 ? present.length : after,
    known,
    missing,
    hint: twin
      ? `Kaynakçada bu yazarın aynı yıldan bir eseri var. Yıllara harf ekleyin: ${year}a, ${year}b.`
      : field('year')
        ? ''
        : 'Yıl yok, “t.y.” (tarih yok) yazılacak.',
  };
}

/** The sources in a reference list, with the citation for each. */
export function citeReferences(present: string[], style: CitationStyle) {
  return parseReferences(present).map((reference) => ({
    text: reference.plain,
    citation: inText(reference.names, reference.year || 't.y.', style),
  }));
}
