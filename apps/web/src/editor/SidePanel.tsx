import type { ReactNode } from 'react';
import { Icon } from './Icon';

interface SidePanelProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
}

export function SidePanel({ title, onClose, children }: SidePanelProps) {
  return (
    <aside className="editor-panel no-print" aria-label={title}>
      <header>
        <h2>{title}</h2>
        <button type="button" className="icon-button" title="Kapat" aria-label="Kapat" onClick={onClose}>
          <Icon name="close" />
        </button>
      </header>
      {children}
    </aside>
  );
}
