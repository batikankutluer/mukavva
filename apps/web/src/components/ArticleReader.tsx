import { useState } from 'react';
import ReactMarkdown from 'react-markdown';
import {
  formatApa7Citation,
  formatTurkishDate,
  type Article,
} from '../lib/content';
import { MarkdownRenderer } from './MarkdownRenderer';

interface ArticleReaderProps {
  article: Article;
  onBack: () => void;
}

export function ArticleReader({ article, onBack }: ArticleReaderProps) {
  const [showRaw, setShowRaw] = useState(false);
  const [copied, setCopied] = useState(false);

  const copyApa = async () => {
    try {
      await navigator.clipboard.writeText(formatApa7Citation(article));
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      // ignore
    }
  };

  return (
    <article>
      <div className="top-actions no-print">
        <button type="button" className="plain-btn" onClick={onBack}>
          ← Arşiv
        </button>

        <div className="action-group">
          <button type="button" className="plain-btn" onClick={copyApa}>
            {copied ? 'APA 7 kopyalandı' : 'APA 7 kopyala'}
          </button>
          <button
            type="button"
            className="plain-btn"
            onClick={() => setShowRaw((v) => !v)}
          >
            {showRaw ? 'Makale görünümü' : '.md kaynağı'}
          </button>
          <button
            type="button"
            className="plain-btn"
            onClick={() => window.print()}
          >
            Yazdır
          </button>
        </div>
      </div>

      <header className="article-header">
        <div className="article-meta">
          {article.eventYear} · {article.tradition} · {article.status}
        </div>
        <h1>{article.title}</h1>
        {article.subtitle && (
          <p className="article-subtitle">{article.subtitle}</p>
        )}
        <div className="article-meta">
          {article.authors.join(', ')} · {formatTurkishDate(article.date)} ·{' '}
          {article.readingMinutes} dk okuma
        </div>
      </header>

      {showRaw ? (
        <pre className="raw-md">
          <code>{article.rawMarkdown}</code>
        </pre>
      ) : (
        <>
          {article.abstract && (
            <section className="abstract">
              <p>
                <strong>Özet:</strong> {article.abstract}
              </p>
              {article.keywords.length > 0 && (
                <p>
                  <em>Anahtar Kelimeler:</em> {article.keywords.join(', ')}
                </p>
              )}
            </section>
          )}

          <MarkdownRenderer content={article.body} />

          {article.references.length > 0 && (
            <section className="references">
              <h2>Kaynakça (APA 7)</h2>
              <ol className="apa-list">
                {article.references.map((ref, idx) => (
                  <li key={idx}>
                    <ReactMarkdown>{ref}</ReactMarkdown>
                  </li>
                ))}
              </ol>
            </section>
          )}

          <div className="article-footnotes">
            <p>
              <strong>YZ Beyanı:</strong> {article.aiAssistance}
            </p>
            <p>
              <strong>Kaynak Dosya:</strong> <code>{article.filePath}</code>
            </p>
          </div>
        </>
      )}
    </article>
  );
}
