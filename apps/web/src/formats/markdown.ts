import { fromArticle, isReferencesLabel, toArticle } from '@hurriyet/core/article';
import type { Content } from '@hurriyet/core/document';
import { generateJSON, type JSONContent } from '@tiptap/core';
import { MarkdownManager } from '@tiptap/markdown';
import { extensions } from '../editor/extensions';
import type { Exporter, Importer } from './format';

const MARKDOWN_MARKS = new Set(['bold', 'italic', 'strike', 'code', 'link']);

let manager: MarkdownManager | undefined;

function textOf(node: JSONContent): string {
  return node.text ?? (node.content ?? []).map(textOf).join('');
}

function isBlank(node: JSONContent): boolean {
  return node.type === 'paragraph' && !node.content?.length;
}

function clean(node: JSONContent): JSONContent {
  const next = { ...node };
  if (node.marks) next.marks = node.marks.filter((mark) => MARKDOWN_MARKS.has(mark.type));
  if (node.content) {
    next.content = node.content.filter((child) => child.type !== 'pageBreak').map(clean);
    // Tiptap writes empty paragraphs as `&nbsp;`, which other clients show as text.
    if (node.type === 'doc') next.content = next.content.filter((child) => !isBlank(child));
  }
  return next;
}

function labelToHeading(node: JSONContent): JSONContent {
  return node.type === 'paragraph' && isReferencesLabel(textOf(node))
    ? { type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: textOf(node) }] }
    : node;
}

export function toMarkdown(document: JSONContent): string {
  manager ??= new MarkdownManager({ extensions });
  const { content = [], ...rest } = clean(document);
  const text = manager.serialize({ ...rest, content: content.map(labelToHeading) }).trim();
  // Tiptap escapes every `&`, also where Markdown reads it literally.
  return `${text.replace(/&amp;(?!#?\w+;)/g, '&')}\n`;
}

/** Adds the Markdown that other clients read to content that only has HTML. */
export function withMarkdown(content: Content): Content {
  if (content.markdown !== undefined || content.html === undefined) return content;
  return { ...content, markdown: toMarkdown(generateJSON(content.html, extensions)) };
}

function today(): string {
  const now = new Date();
  return [now.getFullYear(), now.getMonth() + 1, now.getDate()]
    .map((part) => String(part).padStart(2, '0'))
    .join('-');
}

export const markdownExporter: Exporter = {
  id: 'markdown',
  label: '.md indir',
  async export({ title, content, meta }) {
    const { fileName, text, images } = toArticle(title, toMarkdown(content), meta, today());
    if (!images.length) return { fileName, blob: new Blob([text], { type: 'text/markdown' }) };

    const { zipSync, strToU8 } = await import('fflate');
    const files = { [`content/arastirmalar/${fileName}`]: strToU8(text) };
    for (const image of images) {
      const data = await (await fetch(image.dataUrl)).arrayBuffer();
      files[`apps/web/public/images/${image.fileName}`] = new Uint8Array(data);
    }
    return {
      fileName: fileName.replace(/\.md$/, '.zip'),
      blob: new Blob([zipSync(files)], { type: 'application/zip' }),
      note: 'Görseller olduğu için .zip indirildi; içindekileri repo klasörüne açın.',
    };
  },
};

export const markdownImporter: Importer = {
  extensions: ['.md', '.markdown', '.txt'],
  async import(file, title) {
    const article = fromArticle(await file.text(), title);
    return { title: article.title, content: { markdown: article.markdown }, meta: article.meta };
  },
};
