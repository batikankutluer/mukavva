import {
  estimateReadingMinutes,
  extractHeadings,
  parseFrontmatter,
  type HeadingItem,
} from '@hurriyet/core/frontmatter';

export type ArticleStatus = 'Yayında' | 'Akran Değerlendirmesinde' | 'Taslak';

export interface Article {
  slug: string;
  filePath: string;
  title: string;
  subtitle: string;
  authors: string[];
  date: string;
  eventYear: number;
  period: string;
  tradition: string;
  status: ArticleStatus;
  aiAssistance: string;
  abstract: string;
  keywords: string[];
  references: string[];
  body: string;
  rawMarkdown: string;
  headings: HeadingItem[];
  readingMinutes: number;
}

export interface DocPage {
  title: string;
  subtitle: string;
  filePath: string;
  body: string;
  rawMarkdown: string;
  headings: HeadingItem[];
}

const articleModules = import.meta.glob('../../../../content/arastirmalar/*.md', {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>;

const methodologyRaw = import.meta.glob('../../../../content/metodoloji.md', {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>;

const contributingRaw = import.meta.glob('../../../../content/katki-rehberi.md', {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>;

function asString(value: string | number | string[] | undefined, fallback = ''): string {
  if (typeof value === 'string') return value;
  if (typeof value === 'number') return String(value);
  return fallback;
}

function asStringArray(value: string | number | string[] | undefined): string[] {
  if (Array.isArray(value)) return value;
  if (typeof value === 'string' && value.trim()) return [value.trim()];
  return [];
}

function asNumber(value: string | number | string[] | undefined, fallback = 0): number {
  if (typeof value === 'number' && !Number.isNaN(value)) return value;
  if (typeof value === 'string') {
    const parsed = Number(value);
    if (!Number.isNaN(parsed)) return parsed;
  }
  return fallback;
}

export function getAllArticles(): Article[] {
  const list: Article[] = [];

  for (const [path, raw] of Object.entries(articleModules)) {
    const { data, content } = parseFrontmatter(raw);
    const fileName = path.split('/').pop()?.replace(/\.md$/, '') ?? 'arastirma';
    const slug = asString(data.slug, fileName);
    const statusRaw = asString(data.status, 'Taslak');
    const status: ArticleStatus =
      statusRaw === 'Yayında' || statusRaw === 'Akran Değerlendirmesinde' || statusRaw === 'Taslak'
        ? statusRaw
        : 'Taslak';

    list.push({
      slug,
      filePath: path.replace(/^(?:\.\.\/)+/, ''),
      title: asString(data.title, fileName),
      subtitle: asString(data.subtitle, ''),
      authors: asStringArray(data.authors),
      date: asString(data.date, ''),
      eventYear: asNumber(data.event_year, 0),
      period: asString(data.period, ''),
      tradition: asString(data.tradition, 'Genel'),
      status,
      aiAssistance: asString(
        data.ai_assistance,
        'Yapay zeka kullanım beyanı belirtilmemiştir.'
      ),
      abstract: asString(data.abstract, ''),
      keywords: asStringArray(data.keywords),
      references: asStringArray(data.references),
      body: content,
      rawMarkdown: raw,
      headings: extractHeadings(content),
      readingMinutes: estimateReadingMinutes(content),
    });
  }

  return list.sort((a, b) => b.date.localeCompare(a.date));
}

function loadDocPage(modules: Record<string, string>, fallbackTitle: string): DocPage {
  const entry = Object.entries(modules)[0];
  if (!entry) {
    return {
      title: fallbackTitle,
      subtitle: '',
      filePath: '',
      body: '',
      rawMarkdown: '',
      headings: [],
    };
  }
  const [path, raw] = entry;
  const { data, content } = parseFrontmatter(raw);
  return {
    title: asString(data.title, fallbackTitle),
    subtitle: asString(data.subtitle, ''),
    filePath: path.replace(/^(?:\.\.\/)+/, ''),
    body: content,
    rawMarkdown: raw,
    headings: extractHeadings(content),
  };
}

export const methodologyDoc = loadDocPage(methodologyRaw, 'Araştırma Metodolojisi');
export const contributingDoc = loadDocPage(contributingRaw, 'Katkı Rehberi');

export function formatTurkishDate(isoDate: string): string {
  if (!isoDate) return '';
  const parts = isoDate.split('-').map(Number);
  if (parts.length !== 3 || parts.some(Number.isNaN)) return isoDate;
  const date = new Date(parts[0], parts[1] - 1, parts[2]);
  return date.toLocaleDateString('tr-TR', {
    day: 'numeric',
    month: 'long',
    year: 'numeric',
  });
}

function formatAuthorApa(name: string): string {
  const parts = name.trim().split(/\s+/);
  if (parts.length <= 1) return name;
  // Corporate/collective author check
  if (
    name.includes('Kolektifi') ||
    name.includes('Araştırmaları') ||
    name.includes('Enstitüsü')
  ) {
    return name;
  }
  const lastName = parts[parts.length - 1];
  const initials = parts
    .slice(0, -1)
    .map((p) => `${p[0]?.toUpperCase() ?? ''}.`)
    .join(' ');
  return `${lastName}, ${initials}`;
}

export function formatApa7Citation(article: Article): string {
  const year = article.date.slice(0, 4) || String(new Date().getFullYear());
  const authors =
    article.authors.length > 0
      ? article.authors.map(formatAuthorApa).join(', & ')
      : 'Hürriyet Araştırmaları Kolektifi';
  return `${authors} (${year}). ${article.title}. Hürriyet Araştırmaları Açık Arşivi. ${article.filePath}`;
}

export function formatInTextCitation(article: Article): string {
  const year = article.date.slice(0, 4) || String(new Date().getFullYear());
  const firstAuthor = article.authors[0] ?? 'Hürriyet Araştırmaları Kolektifi';
  const isCollective =
    firstAuthor.includes('Kolektifi') ||
    firstAuthor.includes('Araştırmaları') ||
    firstAuthor.includes('Enstitüsü');
  const shortName = isCollective
    ? firstAuthor
    : firstAuthor.trim().split(/\s+/).pop() ?? firstAuthor;
  return `(${shortName}, ${year})`;
}

export function formatBibTeX(article: Article): string {
  const year = article.date.slice(0, 4) || String(new Date().getFullYear());
  const key = article.slug.replace(/[^a-zA-Z0-9]/g, '_');
  const authorStr =
    article.authors.length > 0
      ? article.authors.join(' and ')
      : 'Hürriyet Araştırmaları Kolektifi';
  return `@article{${key},
  author  = {${authorStr}},
  title   = {${article.title}},
  journal = {Hürriyet Araştırmaları Açık Arşivi},
  year    = {${year}},
  note    = {Kaynak: ${article.filePath}}
}`;
}
