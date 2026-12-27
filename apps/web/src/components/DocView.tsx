import { useState } from 'react';
import type { DocPage } from '../lib/content';
import { MarkdownRenderer } from './MarkdownRenderer';

interface DocViewProps {
  doc: DocPage;
}

export function DocView({ doc }: DocViewProps) {
  const [showRaw, setShowRaw] = useState(false);

  return (
    <article>
      <div className="top-actions no-print">
        <span className="article-meta">
          <code>{doc.filePath}</code>
        </span>
        <button
          type="button"
          className="plain-btn"
          onClick={() => setShowRaw((v) => !v)}
        >
          {showRaw ? 'Okuma görünümü' : '.md kaynağı'}
        </button>
      </div>

      <header className="article-header">
        <h1>{doc.title}</h1>
        {doc.subtitle && <p className="article-subtitle">{doc.subtitle}</p>}
      </header>

      {showRaw ? (
        <pre className="raw-md">
          <code>{doc.rawMarkdown}</code>
        </pre>
      ) : (
        <MarkdownRenderer content={doc.body} />
      )}
    </article>
  );
}
