import { useState } from 'react';
import type { Editor } from '@tiptap/core';

interface LinkPanelProps {
  editor: Editor;
  onClose: () => void;
}

export function LinkPanel({ editor, onClose }: LinkPanelProps) {
  const existing: string = editor.getAttributes('link').href ?? '';
  const [url, setUrl] = useState(existing);
  const [invalid, setInvalid] = useState(false);

  const apply = (event: React.FormEvent) => {
    event.preventDefault();
    const trimmed = url.trim();
    if (!trimmed) return;
    const href = /^(?:[a-z]+:|\/|#)/i.test(trimmed) ? trimmed : `https://${trimmed}`;
    const chain = editor.chain().focus();
    const done =
      editor.state.selection.empty && !existing
        ? chain
            .insertContent({ type: 'text', text: trimmed, marks: [{ type: 'link', attrs: { href } }] })
            .run()
        : chain.extendMarkRange('link').setLink({ href }).run();
    if (done) onClose();
    else setInvalid(true);
  };

  return (
    <form
      className="editor-row"
      onSubmit={apply}
      onKeyDown={(e) => e.key === 'Escape' && onClose()}
    >
      <input
        autoFocus
        aria-label="Bağlantı adresi"
        aria-invalid={invalid}
        placeholder="https://"
        value={url}
        onChange={(e) => {
          setUrl(e.target.value);
          setInvalid(false);
        }}
      />
      <button type="submit">Uygula</button>
      {existing && (
        <button
          type="button"
          onClick={() => {
            editor.chain().focus().extendMarkRange('link').unsetLink().run();
            onClose();
          }}
        >
          Bağlantıyı kaldır
        </button>
      )}
      <button type="button" onClick={onClose}>
        Kapat
      </button>
      {invalid && <span role="alert">Geçersiz adres</span>}
    </form>
  );
}
