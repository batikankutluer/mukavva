import { fromArticle, toArticle, toLintInput } from '../../../packages/core/src/article.ts';
import {
  citeReferences,
  citeSource,
  type CitationStyle,
  type Source,
} from '../../../packages/core/src/cite.ts';
import type { Meta } from '../../../packages/core/src/document.ts';
import { linters } from '../../../packages/core/src/linters.ts';

/** Called from `src/engine.rs`. Everything crosses the border as JSON. */
const api = {
  linters: () => linters.map(({ id, name, hint }) => ({ id, name, hint })),
  lint: (id: string, markdown: string, meta: Meta) =>
    linters.find((linter) => linter.id === id)?.lint(toLintInput(markdown, meta)) ?? [],
  toArticle: (title: string, markdown: string, meta: Meta, date: string) =>
    toArticle(title, markdown, meta, date),
  citeSource: (source: Source, style: CitationStyle, present: string[]) =>
    citeSource(source, style, present),
  citeReferences: (present: string[], style: CitationStyle) => citeReferences(present, style),
  fromArticle: (raw: string, title: string) => fromArticle(raw, title),
};

export type Api = typeof api;

(globalThis as unknown as { callCore: (name: keyof Api, args: string) => string }).callCore = (
  name,
  args
) => JSON.stringify((api[name] as (...args: unknown[]) => unknown)(...JSON.parse(args)));
