import { useEffect } from 'react';
import { Icon } from './Icon';

export interface NoticeContent {
  text: string;
  failed?: boolean;
  /** The document that the notice offers to bring back. */
  trashed?: { id: string; wasOpen: boolean };
}

interface NoticeProps {
  text: string;
  failed?: boolean;
  action?: { label: string; run: () => void };
  onClose?: () => void;
}

const VISIBLE_MS = 10_000;

/** Failures stay until they are closed or solved; the rest goes away by itself. */
export function Notice({ text, failed, action, onClose }: NoticeProps) {
  useEffect(() => {
    if (failed || !onClose) return;
    const timer = setTimeout(onClose, VISIBLE_MS);
    return () => clearTimeout(timer);
  }, [text, failed, onClose]);

  return (
    <div className="notice" data-failed={failed || undefined} role={failed ? 'alert' : 'status'}>
      <Icon name={failed ? 'alert' : 'info'} />
      <span>{text}</span>
      {action && (
        <button type="button" className="outlined" onClick={action.run}>
          {action.label}
        </button>
      )}
      {onClose && (
        <button type="button" className="icon-button" title="Kapat" aria-label="Kapat" onClick={onClose}>
          <Icon name="close" />
        </button>
      )}
    </div>
  );
}
