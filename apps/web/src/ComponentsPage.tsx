import { useEffect, useState } from 'react';
import App from './App';
import { Editor } from './components/Editor';
import { Library } from './components/Library';

const COMPONENTS = [
  { name: 'editor', label: 'Editör' },
  { name: 'library', label: 'Kütüphane' },
];

export function ComponentsPage() {
  const [path, setPath] = useState(window.location.pathname);

  useEffect(() => {
    const onPopState = () => setPath(window.location.pathname);
    window.addEventListener('popstate', onPopState);
    return () => window.removeEventListener('popstate', onPopState);
  }, []);

  const navigate = (next: string) => {
    window.history.pushState(null, '', next);
    setPath(next);
    window.scrollTo(0, 0);
  };

  const [, section, component = '', slug] = path.split('/');
  const name = section === 'components' ? component : '';

  return (
    <>
      <nav className="component-nav no-print" aria-label="Componentler">
        {COMPONENTS.map((c) => (
          <button
            key={c.name}
            type="button"
            aria-current={name === c.name ? 'page' : undefined}
            onClick={() => navigate(`/components/${c.name}`)}
          >
            {c.label}
          </button>
        ))}
      </nav>
      {name === 'editor' && <Editor />}
      {name === 'library' && <Library slug={slug} navigate={navigate} />}
      {!COMPONENTS.some((c) => c.name === name) && (
        <App />
      )}
    </>
  );
}
