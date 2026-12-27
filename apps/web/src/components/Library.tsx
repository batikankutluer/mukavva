import { useMemo, useState } from 'react';
import { getAllArticles } from '../lib/content';
import { ArticleReader } from './ArticleReader';

interface LibraryProps {
  slug?: string;
  navigate: (path: string) => void;
}

const BASE = '/components/library';

export function Library({ slug, navigate }: LibraryProps) {
  const articles = useMemo(() => getAllArticles(), []);
  const [query, setQuery] = useState('');

  if (slug) {
    const article = articles.find((a) => a.slug === slug);
    return (
      <div className="page">
        {article ? (
          <ArticleReader article={article} onBack={() => navigate(BASE)} />
        ) : (
          <p className="empty">Yazı bulunamadı.</p>
        )}
      </div>
    );
  }

  const q = query.trim().toLocaleLowerCase('tr-TR');
  const filtered = articles.filter((a) =>
    [a.title, a.subtitle, a.tradition, String(a.eventYear), ...a.authors, ...a.keywords]
      .join(' ')
      .toLocaleLowerCase('tr-TR')
      .includes(q)
  );

  return (
    <div className="page">
      <h1 className="library-heading">Kütüphane</h1>
      <input
        type="search"
        className="search-input"
        aria-label="Yazılarda ara"
        placeholder="Yazılarda ara..."
        value={query}
        onChange={(e) => setQuery(e.target.value)}
      />
      {filtered.length === 0 ? (
        <p className="empty">Sonuç bulunamadı.</p>
      ) : (
        <ul className="article-list">
          {filtered.map((article) => {
            const path = `${BASE}/${encodeURIComponent(article.slug)}`;
            return (
              <li key={article.slug}>
                <a
                  href={path}
                  className="article-link"
                  onClick={(e) => {
                    if (e.metaKey || e.ctrlKey || e.shiftKey) return;
                    e.preventDefault();
                    navigate(path);
                  }}
                >
                  <span className="list-title">{article.title}</span>
                  <span className="list-meta">
                    {article.authors.join(', ')} · {article.date.slice(0, 4)} ·{' '}
                    {article.status}
                  </span>
                </a>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
