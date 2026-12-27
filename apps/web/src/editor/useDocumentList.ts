import { useCallback, useState } from 'react';
import type { WritingDocument } from '@hurriyet/core/document';
import { library } from '../storage/library';

const NARROW = '(max-width: 800px)';
const OPEN_KEY = 'hurriyet-sidebar';

export const isNarrow = () => window.matchMedia(NARROW).matches;

function wasClosed(): boolean {
  try {
    return localStorage.getItem(OPEN_KEY) === 'closed';
  } catch {
    // The browser blocks storage; opening the document reports it.
    return false;
  }
}

/** State of the document list; it outlives the open document. */
export function useDocumentList() {
  const [open, setOpen] = useState(() => !isNarrow() && !wasClosed());
  const [trashOpen, setTrashOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [documents, setDocuments] = useState<WritingDocument[]>([]);
  const [trash, setTrash] = useState<WritingDocument[]>([]);

  const reload = useCallback(async () => {
    const [nextDocuments, nextTrash] = await Promise.all([library.list(), library.trash()]);
    setDocuments(nextDocuments);
    setTrash(nextTrash);
  }, []);

  const toggle = () => {
    if (!isNarrow()) localStorage.setItem(OPEN_KEY, open ? 'closed' : 'open');
    setOpen(!open);
  };

  return {
    open,
    toggle,
    close: () => setOpen(false),
    trashOpen,
    toggleTrash: () => setTrashOpen(!trashOpen),
    query,
    setQuery,
    documents,
    trash,
    reload,
  };
}

export type DocumentList = ReturnType<typeof useDocumentList>;
