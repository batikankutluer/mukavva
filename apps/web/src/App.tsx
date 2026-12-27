import { useEffect, useMemo, useState } from 'react';
import {
  contributingDoc,
  getAllArticles,
  methodologyDoc,
  type Article,
} from './lib/content';
import { ArticleReader } from './components/ArticleReader';
import { DocView } from './components/DocView';

type Route =
  | { view: 'archive' }
  | { view: 'article'; slug: string }
  | { view: 'methodology' }
  | { view: 'contributing' };

function parseHash(): Route {
  const hash = window.location.hash.replace(/^#\/?/, '');
  if (hash.startsWith('arastirma/')) {
    return {
      view: 'article',
      slug: decodeURIComponent(hash.slice('arastirma/'.length)),
    };
  }
  if (hash === 'metodoloji') return { view: 'methodology' };
  if (hash === 'katki') return { view: 'contributing' };
  return { view: 'archive' };
}

function navigateTo(path: string) {
  window.location.hash = path;
  window.scrollTo(0, 0);
}

export default function App() {
  const articles = useMemo(
    () => [...getAllArticles()].sort((a, b) => a.eventYear - b.eventYear),
    []
  );
  const [route, setRoute] = useState<Route>(() => parseHash());
  const [query, setQuery] = useState('');

  useEffect(() => {
    const onHashChange = () => setRoute(parseHash());
    window.addEventListener('hashchange', onHashChange);
    return () => window.removeEventListener('hashchange', onHashChange);
  }, []);

  const filtered = useMemo(() => {
    const q = query.trim().toLocaleLowerCase('tr-TR');
    if (!q) return articles;
    return articles.filter((a) =>
      [a.title, a.subtitle, a.tradition, String(a.eventYear), ...a.keywords]
        .join(' ')
        .toLocaleLowerCase('tr-TR')
        .includes(q)
    );
  }, [articles, query]);

  const activeArticle: Article | undefined =
    route.view === 'article'
      ? articles.find((a) => a.slug === route.slug)
      : undefined;

  return (
    <div className="page">
      <header className="site-header no-print">
        <a
          href="#/"
          className="site-title"
          onClick={(e) => {
            e.preventDefault();
            navigateTo('/');
          }}
        >
          Hürriyet Araştırmaları
        </a>

        <nav className="site-nav">
          <a
            href="#/"
            className={
              route.view === 'archive' || route.view === 'article'
                ? 'active'
                : ''
            }
            onClick={(e) => {
              e.preventDefault();
              navigateTo('/');
            }}
          >
            Arşiv
          </a>
          <a
            href="#/metodoloji"
            className={route.view === 'methodology' ? 'active' : ''}
            onClick={(e) => {
              e.preventDefault();
              navigateTo('/metodoloji');
            }}
          >
            Metodoloji
          </a>
          <a
            href="#/katki"
            className={route.view === 'contributing' ? 'active' : ''}
            onClick={(e) => {
              e.preventDefault();
              navigateTo('/katki');
            }}
          >
            Katkı
          </a>
        </nav>
      </header>

      <main>
        {route.view === 'article' && activeArticle ? (
          <ArticleReader
            article={activeArticle}
            onBack={() => navigateTo('/')}
          />
        ) : route.view === 'methodology' ? (
          <DocView doc={methodologyDoc} />
        ) : route.view === 'contributing' ? (
          <DocView doc={contributingDoc} />
        ) : (
          <>
            <p className="intro">
              Merkez sağ ve liberteryen geleneğin tarihi üzerine insan emeğine
              dayalı, APA 7 formatında açık kaynaklı Markdown araştırma arşivi.
            </p>

            <input
              type="search"
              className="search-input"
              placeholder="Araştırmalarda ara..."
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />

            {filtered.length === 0 ? (
              <p className="empty">Sonuç bulunamadı.</p>
            ) : (
              <ul className="article-list">
                {filtered.map((article) => (
                  <li key={article.slug}>
                    <a
                      href={`#/arastirma/${encodeURIComponent(article.slug)}`}
                      className="article-link"
                      onClick={(e) => {
                        e.preventDefault();
                        navigateTo(
                          `/arastirma/${encodeURIComponent(article.slug)}`
                        );
                      }}
                    >
                      <div className="list-meta">
                        {article.eventYear} · {article.tradition} ·{' '}
                        {article.status}
                      </div>
                      <span className="list-title">{article.title}</span>
                      {article.subtitle && (
                        <span className="list-subtitle">{article.subtitle}</span>
                      )}
                    </a>
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
      </main>

      <footer className="site-footer no-print">
        Tüm metinler depodaki <code>content/</code> Markdown dosyalarından
        okunur.
      </footer>
    </div>
  );
}
