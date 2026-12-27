import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './index.css';
import './components.css';
import { ComponentsPage } from './ComponentsPage';

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ComponentsPage />
  </StrictMode>
);
