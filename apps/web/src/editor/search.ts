import { Extension } from '@tiptap/core';
import type { Node } from '@tiptap/pm/model';
import { Plugin, PluginKey } from '@tiptap/pm/state';
import { Decoration, DecorationSet } from '@tiptap/pm/view';

export interface Match {
  from: number;
  to: number;
}

interface SearchState {
  query: string;
  current: number;
}

export const searchKey = new PluginKey<SearchState>('search');

/** Case-insensitive for Turkish and English; keeps the length so offsets stay valid. */
function fold(text: string): string {
  const folded = text.toLocaleLowerCase('tr-TR').replace(/ı/g, 'i');
  return folded.length === text.length ? folded : text;
}

export function findMatches(doc: Node, query: string): Match[] {
  const needle = fold(query);
  const matches: Match[] = [];
  if (!needle) return matches;
  doc.descendants((node, pos) => {
    if (!node.isTextblock) return true;
    const text = fold(node.textBetween(0, node.content.size, undefined, '\ufffc'));
    let index = text.indexOf(needle);
    while (index !== -1) {
      const from = pos + 1 + index;
      matches.push({ from, to: from + needle.length });
      index = text.indexOf(needle, index + needle.length);
    }
    return false;
  });
  return matches;
}

export const Search = Extension.create({
  name: 'search',
  addProseMirrorPlugins() {
    return [
      new Plugin<SearchState>({
        key: searchKey,
        state: {
          init: () => ({ query: '', current: 0 }),
          apply: (tr, value) => tr.getMeta(searchKey) ?? value,
        },
        props: {
          decorations(state) {
            const { query, current } = searchKey.getState(state)!;
            if (!query) return null;
            return DecorationSet.create(
              state.doc,
              findMatches(state.doc, query).map(({ from, to }, i) =>
                Decoration.inline(from, to, {
                  class: i === current ? 'search-match current' : 'search-match',
                })
              )
            );
          },
        },
      }),
    ];
  },
});
