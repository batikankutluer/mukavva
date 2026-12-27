import type { Linter, LintInput, LintIssue, Severity } from './linter.ts';
import { compareTurkish, toTurkishLower } from './turkish.ts';

export interface Reference {
  raw: string;
  plain: string;
  /** Surnames, or the single group author / title. */
  names: string[];
  isGroup: boolean;
  year: string;
  title: string;
  sortKey: string[];
}

interface Citation {
  text: string;
  names: string;
  year: string;
  locator: string;
  narrative: boolean;
  start: number;
  end: number;
}

const YEAR = String.raw`(?:\d{4}(?:\/\d{4})?[a-z]?|t\.y\.|n\.d\.|baskıda|in press)`;
const YEARS = `${YEAR}(?:,\\s*${YEAR})*`;
const PARTICLE = String.raw`(?:(?:van|von|de|der|den|del|di|da|la|le|bin|ibn|el|al|ten|ter)\s+)*`;
const WORD = String.raw`${PARTICLE}\p{Lu}[\p{L}\p{M}'’.\-]*`;
const NAME = `${WORD}(?:\\s+${WORD})*`;
const ET_AL = String.raw`(?:vd\.|v\.d\.|ve diğerleri|ve ark\.|et al\.)`;
const INITIALS = String.raw`\p{Lu}\p{Ll}?\.(?:(?: |-| -)\p{Lu}\p{Ll}?\.)*`;

const PARENTHETICAL = new RegExp(
  `^(.+?),\\s*(${YEARS})(?:,\\s*(.+))?$`,
  'u'
);
const NARRATIVE_YEAR = new RegExp(`^(${YEARS})(?:,\\s*(.+))?$`, 'u');
const NARRATIVE_NAMES = new RegExp(
  `(${NAME}(?:\\s+(?:ve|and|&)\\s+${NAME})?(?:\\s+${ET_AL}(?:['’]?\\p{Ll}+)?)?)\\s*$`,
  'u'
);
const NO_COMMA = new RegExp(`^(.+?)\\s+(${YEAR})$`, 'u');
const SIGNAL =
  /^(?:(?:bkz\.?|krş\.?|örn\.?|ör\.|ayrıca|see also|see|e\.g\.|cf\.),?\s+)+/iu;
const SECONDARY = /^.*(?:aktaran|akt\.|as cited in)\s+/iu;
const MONTHS =
  /^(?:ocak|şubat|mart|nisan|mayıs|haziran|temmuz|ağustos|eylül|ekim|kasım|aralık)$/u;
const REFERENCE_DATE =
  /\(((?:ca\. )?\d{4}[a-z]?(?:[–-]\d{4})?(?:, [^()]+)?|t\.y\.|n\.d\.|baskıda|in press)\)/u;
const DOI = /10\.\d{4,9}\/[^\s]+/u;

function normalize(text: string): string {
  return toTurkishLower(
    text
      .normalize('NFC')
      .replace(/[*_]/g, '')
      .replace(/’/g, "'")
      .replace(/\s+/g, ' ')
      .trim()
  );
}

function normalizeYear(year: string): string {
  if (year === 'n.d.') return 't.y.';
  if (year === 'in press') return 'baskıda';
  return year.split('/').pop()!;
}

function stripSuffix(name: string): string {
  return name.replace(/['’]\p{Ll}+$/u, '').trim();
}

function stripEmphasis(text: string): string {
  return text
    .replace(/\*/g, '')
    .replace(/(^|[\s(])_([^_]+)_(?=$|[\s.,;:)])/g, '$1$2')
    .trim();
}

/** Blanks out code and link targets while keeping every offset unchanged. */
function maskMarkdown(body: string): string {
  const blank = (match: string) => match.replace(/[^\n]/g, ' ');
  return body
    .replace(/```[\s\S]*?(?:```|$)/g, blank)
    .replace(/`[^`\n]+`/g, blank)
    .replace(/<!--[\s\S]*?-->/g, blank)
    .replace(/<\/?span\b[^>]*>/g, blank)
    .replace(/(?<=\])\([^()\s]+\)/g, blank);
}

interface ParsedAuthors {
  names: string[];
  isGroup: boolean;
  sortKey: string[];
  problems: string[];
}

function parseAuthors(raw: string): ParsedAuthors {
  const problems: string[] = [];
  const role = /\s*\((?:Eds?|Der|Haz|Çev|Trans)\.\)(\.?)$/u.exec(raw);
  if (role && !role[1]) problems.push('Editör bilgisinden sonra nokta gerekir: `(Ed.).`');
  const text = role ? raw.slice(0, role.index).trim() : raw.trim();

  const person = new RegExp(
    `^([^,&()]+), (${INITIALS})(?:, (?:Jr\\.|Sr\\.|I{2,3}|IV))?`,
    'u'
  );
  const names: string[] = [];
  const sortKey: string[] = [];
  let rest = text;
  let separator = '';

  while (rest) {
    const match = person.exec(rest);
    if (!match) break;
    names.push(match[1].trim());
    sortKey.push(`${match[1].replace(/[\s'’-]/g, '')} ${match[2]}`);
    rest = rest.slice(match[0].length);
    const sep = /^(?:,? (?:\. \. \.|…|\.\.\.),? |,? & |,? ve |, )/u.exec(rest);
    if (!sep) break;
    separator = sep[0];
    if (/ve/.test(separator)) problems.push('Son yazardan önce “ve” değil “&” kullanın.');
    else if (separator === ' & ') problems.push('“&” işaretinden önce virgül gerekir: `, &`');
    rest = rest.slice(separator.length);
  }

  if (names.length > 0) {
    if (rest && /&|ve/.test(separator) && !rest.includes(',')) {
      names.push(rest.replace(/\.$/, ''));
      sortKey.push(rest);
    } else if (rest) {
      problems.push('Yazarları `Soyad, A. A., & Soyad, B. B.` biçiminde yazın.');
    } else if (names.length > 1 && separator === ', ') {
      problems.push('Son yazardan önce “&” gerekir.');
    }
    return { names, isGroup: false, sortKey, problems };
  }

  const inverted = /^([^\s,]+),\s*(\S+(?:\s+\S+){0,2})$/u.exec(text);
  if (inverted) {
    problems.push('Yazar adını `Soyad, A. A.` biçiminde yazın; adlar yalnızca baş harf olmalı.');
    return { names: [inverted[1]], isGroup: false, sortKey: [text], problems };
  }

  if (!role && !/[.?!]$/.test(text)) {
    problems.push('Yazardan sonra nokta gerekir. Kişi adları `Soyad, A. A.` biçiminde yazılır.');
  }
  const group = text.replace(/\.$/, '');
  return { names: [group], isGroup: true, sortKey: [group], problems };
}

function parseReference(raw: string): { reference: Reference; problems: string[] } {
  const plain = stripEmphasis(raw);
  const date = REFERENCE_DATE.exec(plain);
  if (!date) {
    const comma = plain.split(',')[0];
    return {
      reference: {
        raw,
        plain,
        names: [comma],
        isGroup: false,
        year: '',
        title: '',
        sortKey: [plain],
      },
      problems: ['Yayın yılı `(2020).` biçiminde olmalı; tarih yoksa `(t.y.).` yazın.'],
    };
  }

  const { problems, ...authors } = parseAuthors(plain.slice(0, date.index).trim());
  const after = plain.slice(date.index + date[0].length);
  if (!after.startsWith('.')) problems.push('Yıl parantezinden sonra nokta gerekir: `(2020).`');
  const rest = after.replace(/^\.?\s*/, '');
  const title = /^.+?(?:[.?!](?=\s)|$)/u.exec(rest)?.[0] ?? '';

  return {
    reference: {
      raw,
      plain,
      ...authors,
      year: normalizeYear(date[1].replace(/^ca\. /, '').split(',')[0]),
      title: title.replace(/\.$/, ''),
    },
    problems,
  };
}

export function parseReferences(references: string[]): Reference[] {
  return references.map((raw) => parseReference(raw).reference);
}

export function compareReferences(a: Reference, b: Reference): number {
  for (let i = 0; i < Math.min(a.sortKey.length, b.sortKey.length); i++) {
    const order = compareTurkish(a.sortKey[i], b.sortKey[i]);
    if (order) return order;
  }
  if (a.sortKey.length !== b.sortKey.length) return a.sortKey.length - b.sortKey.length;
  const rank = (year: string) => (year === 't.y.' ? '0' : year === 'baskıda' ? '9999z' : year);
  return rank(a.year).localeCompare(rank(b.year));
}

function looksTitleCased(title: string): boolean {
  const words = title
    .replace(/([:?!.–—])\s+\S+/gu, '$1')
    .split(/\s+/)
    .slice(1)
    .filter((word) => /^\p{L}{4,}/u.test(word));
  const capitalized = words.filter((word) => /^\p{Lu}/u.test(word));
  return capitalized.length >= 2 && capitalized.length === words.length;
}

function lintReferences(references: Reference[], problems: string[][]): LintIssue[] {
  const issues: LintIssue[] = [];
  const add = (position: number, rule: string, severity: Severity, message: string) =>
    issues.push({
      rule,
      severity,
      message,
      excerpt: references[position].plain,
      part: 'references',
      position,
    });

  references.forEach((ref, i) => {
    for (const message of problems[i]) add(i, 'kaynak-bicimi', 'error', message);

    const doi = DOI.exec(ref.plain);
    if (
      doi &&
      (!ref.plain.slice(0, doi.index).endsWith('https://doi.org/') ||
        /\bdoi\s*:/i.test(ref.plain))
    ) {
      add(i, 'doi-bicimi', 'error', 'DOI’yi `https://doi.org/10.xxxx/...` biçiminde yazın.');
    }

    if (/https?:\/\/\S+\.$/.test(ref.plain)) {
      add(i, 'kaynak-sonu', 'error', 'DOI veya URL’den sonra nokta konmaz.');
    } else if (!/https?:\/\/\S+$/.test(ref.plain) && !doi && !/[.?!)]$/.test(ref.plain)) {
      add(i, 'kaynak-sonu', 'error', 'Kaynak nokta ile bitmeli.');
    }

    if (i > 0 && compareReferences(references[i - 1], ref) > 0) {
      add(
        i,
        'alfabetik-sira',
        'error',
        `Kaynakça alfabetik değil: ${ref.names[0]}, ${references[i - 1].names[0]} kaydından önce gelmeli.`
      );
    }

    const twin = references.findIndex(
      (other, j) =>
        j < i &&
        ref.year !== '' &&
        other.year === ref.year &&
        other.sortKey.join('|') === ref.sortKey.join('|')
    );
    if (twin !== -1) {
      add(
        i,
        'ayni-yil',
        'error',
        `Aynı yazar ve yıl iki kez var; yıllara harf ekleyin: ${ref.year}a, ${ref.year}b.`
      );
    }

    if (!/\*[^*]+\*|(^|\s)_[^_]+_/.test(ref.raw)) {
      add(i, 'italik', 'warning', 'Kitap veya dergi adı italik olmalı.');
    }
    if (looksTitleCased(ref.title)) {
      add(
        i,
        'baslik-harfleri',
        'warning',
        'Eser başlığında yalnızca ilk sözcük ve özel adlar büyük harfle başlar.'
      );
    }
    if (/(?<![\d-])\d+-\d+(?![\d-])/.test(ref.plain.replace(/https?:\/\/\S+/g, ''))) {
      add(i, 'sayfa-araligi', 'warning', 'Sayı aralığında kısa çizgi değil “–” kullanın.');
    }
  });

  return issues;
}

function isCitationName(names: string): boolean {
  const first = names.split(/\s+/)[0];
  return (
    new RegExp(`^["“]?${PARTICLE}\\p{Lu}`, 'u').test(names) &&
    !MONTHS.test(normalize(first)) &&
    names.split(/\s+/).length <= 14
  );
}

function nameParts(names: string): string[] {
  return names
    .replace(new RegExp(`,?\\s*${ET_AL}.*$`, 'u'), '')
    .split(/\s*,?\s*(?:&|\s(?:ve|and)\s)\s*|\s*,\s*/u)
    .map((name) => stripSuffix(name.replace(/^(?:\p{Lu}\.\s*)+/u, '')))
    .filter(Boolean);
}

function endsWithName(text: string, name: string): boolean {
  const a = normalize(text);
  const b = normalize(name);
  return a === b || a.endsWith(` ${b}`);
}

function distance(a: string, b: string): number {
  let row = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let j = 1; j <= b.length; j++) {
      next[j] = Math.min(
        row[j] + 1,
        next[j - 1] + 1,
        row[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1)
      );
    }
    row = next;
  }
  return row[b.length];
}

function lintBody(
  body: string,
  references: Reference[],
  ignore: Set<string>
): LintIssue[] {
  const issues: LintIssue[] = [];
  const text = maskMarkdown(body);
  const citations: Citation[] = [];
  const cited = new Set<Reference>();
  const abbreviations = new Map<string, string>();

  const add = (
    citation: Pick<Citation, 'text' | 'start'>,
    rule: string,
    severity: Severity,
    message: string
  ) =>
    issues.push({
      rule,
      severity,
      message,
      excerpt: citation.text,
      part: 'body',
      position: citation.start,
    });

  const startsWithReference = (name: string) =>
    references.some((ref) => normalize(ref.names[0]) === normalize(name));

  for (const match of text.matchAll(/\(([^()]+)\)/g)) {
    if (ignore.has(match[0])) continue;
    const start = match.index;
    const end = start + match[0].length;
    const inner = match[1].replace(/\*/g, '').replace(/\s+/g, ' ').trim();
    const before = text.slice(Math.max(0, start - 200), start);

    const narrativeYear = NARRATIVE_YEAR.exec(inner);
    if (narrativeYear) {
      const names = NARRATIVE_NAMES.exec(before.replace(/\*/g, ''))?.[1];
      if (!names) continue;
      for (const year of narrativeYear[1].split(/,\s*/)) {
        citations.push({
          text: `${names} ${match[0]}`,
          names,
          year: normalizeYear(year),
          locator: narrativeYear[2] ?? '',
          narrative: true,
          start,
          end,
        });
      }
      continue;
    }

    for (const segment of inner.split(/\s*;\s*/)) {
      const part = segment.replace(SECONDARY, '').replace(SIGNAL, '');
      const parsed = PARENTHETICAL.exec(part);
      if (!parsed) {
        const noComma = NO_COMMA.exec(part);
        if (noComma && nameParts(noComma[1]).some(startsWithReference)) {
          add(
            { text: match[0], start },
            'atif-bicimi',
            'error',
            `Yazar ile yıl arasında virgül gerekir: (${noComma[1]}, ${noComma[2]})`
          );
          for (const ref of references) {
            if (
              ref.year === normalizeYear(noComma[2]) &&
              normalize(ref.names[0]) === normalize(nameParts(noComma[1])[0])
            ) {
              cited.add(ref);
            }
          }
        }
        continue;
      }
      if (!isCitationName(parsed[1])) continue;

      const bracket = /^(.+?)\s*\[([^\]]+)\]$/u.exec(parsed[1]);
      if (bracket) abbreviations.set(normalize(bracket[2]), bracket[1]);
      const names = bracket ? bracket[1] : parsed[1];
      const group = references.find(
        (ref) => ref.isGroup && endsWithName(before, ref.names[0])
      );
      if (group && /^\p{Lu}[\p{L}]+$/u.test(names)) {
        abbreviations.set(normalize(names), group.names[0]);
      }

      for (const year of parsed[2].split(/,\s*/)) {
        citations.push({
          text: match[0],
          names,
          year: normalizeYear(year),
          locator: parsed[3] ?? '',
          narrative: false,
          start,
          end,
        });
      }
    }
  }

  for (const citation of citations) {
    const { narrative, year } = citation;
    const names = abbreviations.get(normalize(stripSuffix(citation.names))) ?? citation.names;
    const whole = stripSuffix(names.replace(/["“”]/g, ''));

    const groups = references.filter(
      (ref) =>
        ref.isGroup &&
        (narrative ? endsWithName(whole, ref.names[0]) : normalize(whole) === normalize(ref.names[0]))
    );
    const parts = nameParts(names);
    const hasEtAl = new RegExp(ET_AL, 'u').test(names);
    const sameFirst = groups.length
      ? groups
      : references.filter(
          (ref) =>
            !ref.isGroup &&
            parts.length > 0 &&
            (narrative
              ? endsWithName(parts[0], ref.names[0])
              : normalize(parts[0]) === normalize(ref.names[0]))
        );

    if (sameFirst.length === 0) {
      if (narrative) {
        const wordCount = parts[0]?.split(/\s+/).length ?? 0;
        if (wordCount === 1 && !MONTHS.test(normalize(parts[0]))) {
          add(
            citation,
            'kaynakcada-yok',
            hasEtAl ? 'error' : 'warning',
            hasEtAl
              ? 'Bu atıf kaynakçada yok.'
              : 'Bu bir atıfsa kaynakçada karşılığı yok.'
          );
        }
        continue;
      }
      const near = references.find(
        (ref) =>
          ref.year === year &&
          parts[0]?.length > 3 &&
          distance(normalize(parts[0]), normalize(ref.names[0])) === 1
      );
      if (near) cited.add(near);
      add(
        citation,
        'kaynakcada-yok',
        'error',
        near
          ? `${parts[0]} kaynakçada yok. ${near.names[0]} mi demek istediniz?`
          : `${whole}, ${year} kaynakçada yok.`
      );
      continue;
    }

    const sameYear = sameFirst.filter((ref) => ref.year === year);
    if (sameYear.length === 0) {
      const years = [...new Set(sameFirst.map((ref) => ref.year || 'yılı okunamadı'))];
      add(
        citation,
        'yil-uyusmuyor',
        'error',
        `${sameFirst[0].names[0]} için kaynakçadaki yıl farklı: ${years.join(', ')}.`
      );
      if (sameFirst.length === 1) cited.add(sameFirst[0]);
      continue;
    }

    if (groups.length) {
      sameYear.forEach((ref) => cited.add(ref));
      continue;
    }

    const others = parts.slice(1).map(normalize);
    const sameNames = sameYear.filter((ref) =>
      others.every((name, i) => normalize(ref.names[i + 1] ?? '') === name)
    );
    const expected = (ref: Reference) =>
      ref.names.length >= 3
        ? hasEtAl && (parts.length === 1 || sameYear.length > 1)
        : !hasEtAl && parts.length === ref.names.length;
    const target = sameNames.find(expected) ?? sameNames[0] ?? sameYear[0];
    cited.add(target);

    const [first, second] = target.names;
    if (!expected(target) || !sameNames.length) {
      const correct =
        target.names.length >= 3
          ? `${first} vd.`
          : target.names.length === 2
            ? `${first} ${narrative ? 've' : '&'} ${second}`
            : first;
      add(
        citation,
        'yazar-sayisi',
        'error',
        `Kaynakçaya göre yazar kısmı “${correct}” olmalı.`
      );
    } else if (parts.length > 1) {
      if (!narrative && /\s(?:ve|and)\s/u.test(names)) {
        add(citation, 've-isareti', 'error', 'Parantez içinde “ve” değil “&” kullanın.');
      }
      if (narrative && names.includes('&')) {
        add(citation, 've-isareti', 'error', 'Cümle içinde “&” değil “ve” kullanın.');
      }
    }
    if (hasEtAl && !/vd\./u.test(names)) {
      add(citation, 'vd-kisaltmasi', 'warning', 'Türkçe metinde “vd.” kullanın.');
    }
  }

  for (const quote of text.matchAll(/["“]([^"“”\n]+)["”]/gu)) {
    if (quote[1].trim().split(/\s+/).length < 5) continue;
    const start = quote.index;
    const end = start + quote[0].length;
    const near =
      citations.find((c) => c.start >= end && c.start - end <= 3) ??
      citations.findLast(
        (c) => c.narrative && c.end <= start && !/[.\n]/.test(text.slice(c.end, start))
      );
    if (!near || near.locator) continue;
    if (/^[.,]?\s*\((?:s|ss|p|pp|par|para|böl)\.\s/u.test(text.slice(end, end + 12))) continue;
    add(
      { text: quote[0], start },
      'sayfa-numarasi',
      'warning',
      'Doğrudan alıntıda sayfa numarası gerekir: (Soyad, 2020, s. 15)'
    );
  }

  references.forEach((ref, i) => {
    if (!cited.has(ref)) {
      issues.push({
        rule: 'atifsiz-kaynak',
        severity: 'error',
        message: 'Bu esere metinde atıf yok.',
        excerpt: ref.plain,
        part: 'references',
        position: i,
      });
    }
  });

  return issues;
}

export function lintApa({ body, references, ignore = [] }: LintInput): LintIssue[] {
  const parsed = references.map(parseReference);
  const refs = parsed.map((item) => item.reference);
  return [
    ...lintBody(body, refs, new Set(ignore)),
    ...lintReferences(refs, parsed.map((item) => item.problems)),
  ].sort((a, b) =>
    a.part === b.part ? a.position - b.position : a.part === 'body' ? -1 : 1
  );
}

export function extractDoi(reference: string): string | null {
  return DOI.exec(stripEmphasis(reference))?.[0].replace(/[.,;]$/, '') ?? null;
}

export function titlesMatch(a: string, b: string): boolean {
  const words = (title: string) =>
    new Set(normalize(title).match(/[\p{L}\p{N}]{3,}/gu) ?? []);
  const left = words(a);
  const right = words(b);
  const shared = [...left].filter((word) => right.has(word)).length;
  return shared >= Math.min(left.size, right.size) / 2;
}

export const apaLinter: Linter = {
  id: 'apa7',
  name: 'APA 7',
  hint: 'Kaynakları, “Kaynakça” adlı bir başlığın altına her satıra bir kaynak gelecek biçimde yazın.',
  lint: lintApa,
};
