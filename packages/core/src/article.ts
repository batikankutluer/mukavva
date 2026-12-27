import { DEFAULT_TITLE, type Meta } from './document.ts';
import { parseFrontmatter, slugifyHeading } from './frontmatter.ts';
import type { LintInput } from './linter.ts';
import { toTurkishLower } from './turkish.ts';

const REFERENCES_HEADING = /^(?:kaynakça|kaynaklar|references)$/;

export function isReferencesLabel(text: string): boolean {
  return REFERENCES_HEADING.test(toTurkishLower(text.trim()));
}

interface SplitMarkdown {
  body: string;
  references: string[];
}

/** Removes the color and font of text and the alignment of a paragraph. */
function stripTags(text: string): string {
  return text.replace(/<\/?span\b[^>]*>|<!--.*?-->/g, '');
}

/** Separates the entries below a "Kaynakça" heading from the rest of the text. */
export function splitReferences(markdown: string): SplitMarkdown {
  const body: string[] = [];
  const references: string[] = [];
  let entry: string[] = [];
  let inReferences = false;
  let fence = '';
  const flush = () => {
    if (entry.length) references.push(entry.join(' '));
    entry = [];
  };
  for (const line of markdown.replace(/\r\n/g, '\n').split('\n')) {
    const marker = /^\s*(```|~~~)/.exec(line)?.[1] ?? '';
    if (marker) fence = fence ? (marker === fence ? '' : fence) : marker;
    const heading = fence ? null : /^#{1,6}\s+(.+?)\s*#*\s*$/.exec(line);
    if (heading) {
      flush();
      inReferences = isReferencesLabel(stripTags(heading[1]).replace(/[*_]/g, ''));
      if (inReferences) continue;
    }
    // Footnotes are written at the end of the text, behind the references.
    if (inReferences && !fence && /^\[\^[^\]]+\]:/.test(line)) {
      flush();
      body.push('', line);
    } else if (!inReferences) body.push(line);
    else if (line.trim()) {
      const text = stripTags(line).trim().replace(/^(?:[-*+]|\d{1,3}[.)])\s+/, '');
      if (text !== stripTags(line).trim()) flush();
      entry.push(text);
    } else flush();
  }
  flush();
  return { body: body.join('\n'), references };
}

export function toLintInput(markdown: string, meta: Meta = {}): LintInput {
  const ignore = meta.apa_ignore;
  return { ...splitReferences(markdown), ignore: Array.isArray(ignore) ? ignore : [] };
}

function quote(text: string): string {
  return `"${text.replace(/\s+/g, ' ').trim().replace(/"/g, '\\"')}"`;
}

function field(key: string, value: Meta[string]): string[] {
  if (Array.isArray(value)) return [`${key}:`, ...value.map((item) => `  - ${quote(item)}`)];
  return [`${key}: ${typeof value === 'number' ? value : quote(value)}`];
}

export interface ArticleImage {
  fileName: string;
  dataUrl: string;
}

export interface Article {
  fileName: string;
  text: string;
  images: ArticleImage[];
}

/** Removes the notes a writer left on the text for themselves. */
function stripNotes(markdown: string): string {
  const open: boolean[] = [];
  return markdown.replace(/<span\b[^>]*>|<\/span>/g, (tag) => {
    if (tag !== '</span>') open.push(tag.startsWith('<span data-note='));
    const note = tag === '</span>' ? open.pop() : open.at(-1);
    return note ? '' : tag;
  });
}

/** Turns a document into the repository's article format. */
export function toArticle(title: string, markdown: string, meta: Meta, date: string): Article {
  // An imported slug can be any text, but this one ends up in file names.
  const slug = slugifyHeading(String(meta.slug ?? '')) || slugifyHeading(title) || 'taslak';
  const images: ArticleImage[] = [];
  const { body, references } = splitReferences(stripNotes(markdown));
  const extract = (dataUrl: string, type: string) => {
    const fileName = `${slug}-${images.length + 1}.${type === 'jpeg' ? 'jpg' : type}`;
    images.push({ fileName, dataUrl });
    return `/images/${fileName}`;
  };
  const text = body.replace(
    /(!\[[^\]]*\]\()(data:image\/([a-z]+)[^)\s]*)/g,
    (_match, start: string, dataUrl: string, type: string) => start + extract(dataUrl, type)
  );
  const cover = String(meta.cover ?? '');
  const coverType = /^data:image\/([a-z]+)/.exec(cover)?.[1];
  const fields: Meta = {
    title,
    subtitle: '',
    slug,
    authors: [],
    date,
    event_year: [],
    period: '',
    tradition: '',
    status: 'Taslak',
    ai_assistance: 'Belirtilmedi',
    abstract: '',
    keywords: [],
    ...meta,
    references,
  };
  fields.slug = slug;
  if (coverType) fields.cover = extract(cover, coverType);
  const frontmatter = Object.entries(fields).flatMap(([key, value]) => field(key, value));
  return {
    fileName: `${slug}.md`,
    text: `---\n${frontmatter.join('\n')}\n---\n\n${text.trim()}\n`,
    images,
  };
}

export function fromArticle(raw: string, fallbackTitle: string) {
  const { data, content } = parseFrontmatter(raw);
  const { title, references, ...meta } = data;
  const list =
    Array.isArray(references) && references.length
      ? `\n\n## Kaynakça\n\n${references.join('\n\n')}`
      : '';
  return {
    title: typeof title === 'string' && title ? title : fallbackTitle || DEFAULT_TITLE,
    markdown: `${content}${list}\n`,
    meta,
  };
}
