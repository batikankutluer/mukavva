import { useEffect, useMemo, useState } from 'react';
import type { Editor } from '@tiptap/core';
import type { Node } from '@tiptap/pm/model';
import { findMatches, searchKey } from './search';

interface FindPanelProps {
  editor: Editor;
  doc: Node;
  onClose: () => void;
}

export function FindPanel({ editor, doc, onClose }: FindPanelProps) {
  const [query, setQuery] = useState('');
  const [replacement, setReplacement] = useState('');
  const [index, setIndex] = useState(0);
  const matches = useMemo(() => findMatches(doc, query), [doc, query]);
  const current = matches.length ? index % matches.length : 0;

  useEffect(() => {
    editor.view.dispatch(editor.state.tr.setMeta(searchKey, { query, current }));
    editor.view.dom.querySelector('.search-match.current')?.scrollIntoView({ block: 'center' });
  }, [editor, query, current]);

  useEffect(
    () => () => {
      if (!editor.isDestroyed) {
        editor.view.dispatch(editor.state.tr.setMeta(searchKey, { query: '', current: 0 }));
      }
    },
    [editor]
  );

  const move = (step: number) => {
    if (matches.length) setIndex((current + step + matches.length) % matches.length);
  };

  const replace = (targets: typeof matches) => {
    const { tr } = editor.state;
    for (const { from, to } of [...targets].reverse()) {
      if (replacement) tr.insertText(replacement, from, to);
      else tr.delete(from, to);
    }
    editor.view.dispatch(tr);
  };

  return (
    <div className="editor-row" role="search" onKeyDown={(e) => e.key === 'Escape' && onClose()}>
      <input
        autoFocus
        aria-label="Bul"
        placeholder="Bul"
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          setIndex(0);
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && !e.metaKey && !e.ctrlKey) move(e.shiftKey ? -1 : 1);
        }}
      />
      <span aria-live="polite">
        {matches.length ? current + 1 : 0}/{matches.length}
      </span>
      <button type="button" aria-label="Önceki" disabled={!matches.length} onClick={() => move(-1)}>
        ↑
      </button>
      <button type="button" aria-label="Sonraki" disabled={!matches.length} onClick={() => move(1)}>
        ↓
      </button>
      <input
        aria-label="Yeni metin"
        placeholder="Yeni metin"
        value={replacement}
        onChange={(e) => setReplacement(e.target.value)}
      />
      <button type="button" disabled={!matches.length} onClick={() => replace([matches[current]])}>
        Değiştir
      </button>
      <button type="button" disabled={!matches.length} onClick={() => replace(matches)}>
        Tümünü değiştir
      </button>
      <button type="button" onClick={onClose}>
        Kapat
      </button>
    </div>
  );
}
