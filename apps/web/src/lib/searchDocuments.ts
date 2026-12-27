import { marked } from 'marked';
import type { Content, WritingDocument } from '@hurriyet/core/document';
import { toTurkishLower } from '@hurriyet/core/turkish';

const ENTITIES: Record<string, string> = {
  '&nbsp;': ' ',
  '&lt;': '<',
  '&gt;': '>',
  '&quot;': '"',
  '&#39;': "'",
  '&amp;': '&',
};

function plainText({ html, markdown }: Content): string {
  return (html ?? marked.parse(markdown ?? '', { async: false }))
    .replace(/<\/(?:p|h\d|li|td|th|pre)>|<br[^>]*>/g, ' ')
    .replace(/<(?:"[^"]*"|[^">])*>/g, (tag) => {
      const alt = /^<img\b.*?\salt="([^"]*)"/s.exec(tag);
      return alt ? ` ${alt[1]} ` : '';
    })
    .replace(/&(?:nbsp|lt|gt|quot|#39|amp);/g, (entity) => ENTITIES[entity]);
}

export function searchDocuments(documents: WritingDocument[], query: string): WritingDocument[] {
  const text = toTurkishLower(query.trim());
  if (!text) return documents;
  return documents.filter(({ title, content }) =>
    toTurkishLower(`${title}\n${plainText(content)}`).includes(text)
  );
}
