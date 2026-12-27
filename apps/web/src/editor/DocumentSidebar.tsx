import { useMemo } from 'react';
import { DEFAULT_TITLE, type WritingDocument } from '@hurriyet/core/document';
import { searchDocuments } from '../lib/searchDocuments';
import { Icon } from './Icon';
import type { DocumentList } from './useDocumentList';

interface DocumentSidebarProps {
  list: DocumentList;
  currentId: string;
  onNew: () => void;
  onOpen: (id: string) => void;
  onRemove: (document: WritingDocument) => void;
  onPutBack: (id: string) => void;
  onPurge: (document: WritingDocument) => void;
}

const time = (value: number) =>
  new Date(value).toLocaleString('tr-TR', { dateStyle: 'short', timeStyle: 'short' });

export function DocumentSidebar({
  list,
  currentId,
  onNew,
  onOpen,
  onRemove,
  onPutBack,
  onPurge,
}: DocumentSidebarProps) {
  const { documents, trash, query, trashOpen } = list;
  const found = useMemo(() => searchDocuments(documents, query), [documents, query]);

  return (
    <>
      <div className="sidebar-backdrop no-print" onClick={list.close} />
      <aside
        className="editor-sidebar no-print"
        aria-label="Yazılarım"
        onKeyDown={(e) => {
          if (e.key === 'Escape' && !query) list.close();
        }}
      >
        <button type="button" className="outlined" onClick={onNew}>
          <Icon name="plus" /> Yeni yazı
        </button>
        <input
          type="search"
          aria-label="Yazılarda ara"
          placeholder="Yazılarda ara"
          value={query}
          onChange={(e) => list.setQuery(e.target.value)}
        />
        <ul className="sidebar-documents">
          {found.map((document) => (
            <li key={document.id}>
              <button
                type="button"
                className="sidebar-document"
                aria-current={document.id === currentId || undefined}
                onClick={() => onOpen(document.id)}
              >
                {document.title || DEFAULT_TITLE}
                <span>{time(document.updatedAt)}</span>
              </button>
              <button
                type="button"
                className="icon-button"
                title="Çöp kutusuna taşı"
                aria-label={`“${document.title}” yazısını çöp kutusuna taşı`}
                onClick={() => onRemove(document)}
              >
                <Icon name="trash" />
              </button>
            </li>
          ))}
          {found.length === 0 && <li className="hint">Sonuç bulunamadı.</li>}
        </ul>
        {trash.length > 0 && (
          <div className="sidebar-trash">
            <button type="button" aria-expanded={trashOpen} onClick={list.toggleTrash}>
              <Icon name={trashOpen ? 'down' : 'next'} /> Çöp kutusu ({trash.length})
            </button>
            {trashOpen && (
              <ul>
                {trash.map((document) => (
                  <li key={document.id}>
                    <span>{document.title || DEFAULT_TITLE}</span>
                    <button
                      type="button"
                      className="icon-button"
                      title="Geri al"
                      aria-label={`“${document.title}” yazısını geri al`}
                      onClick={() => onPutBack(document.id)}
                    >
                      <Icon name="undo" />
                    </button>
                    <button
                      type="button"
                      className="icon-button"
                      title="Kalıcı sil…"
                      aria-label={`“${document.title}” yazısını kalıcı olarak sil`}
                      onClick={() => onPurge(document)}
                    >
                      <Icon name="trash" />
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
      </aside>
    </>
  );
}
