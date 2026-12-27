import type { Content } from '@hurriyet/core/document';

export function editorContent({ html, markdown }: Content) {
  return html === undefined
    ? { content: markdown ?? '', contentType: 'markdown' as const }
    : { content: html, contentType: 'html' as const };
}
