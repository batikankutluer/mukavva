export type Meta = Record<string, string | number | string[]>;

/**
 * The text of a document. `html` keeps all formatting and wins when present;
 * `markdown` is what every client can read. An editor that only understands
 * Markdown drops `html` when it changes the text.
 */
export interface Content {
  html?: string;
  markdown?: string;
}

export interface WritingDocument {
  id: string;
  title: string;
  content: Content;
  /** Frontmatter of an imported article, kept so that exporting does not lose it. */
  meta: Meta;
  /** Grows by one with every save; protects against overwriting newer text. */
  revision: number;
  createdAt: number;
  updatedAt: number;
  /** Set while the document is in the trash. */
  deletedAt: number | null;
}

export interface DocumentVersion {
  id: string;
  documentId: string;
  title: string;
  content: Content;
  meta: Meta;
  savedAt: number;
}

export const DEFAULT_TITLE = 'Adsız doküman';

export function createId(now = Date.now()): string {
  return `${now.toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

export function sameText(
  a: Pick<WritingDocument, 'title' | 'content'>,
  b: Pick<WritingDocument, 'title' | 'content'>
): boolean {
  if (a.title !== b.title) return false;
  if (a.content.html !== undefined && b.content.html !== undefined) {
    return a.content.html === b.content.html;
  }
  return a.content.markdown !== undefined && a.content.markdown === b.content.markdown;
}
