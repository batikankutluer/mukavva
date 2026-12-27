import { EditorContent, useEditor } from '@tiptap/react';
import type { DocumentVersion } from '@hurriyet/core/document';
import { editorContent } from './content';
import { extensions } from './extensions';

/** Shows a version in its own read-only editor, so the open text stays as it is. */
export function VersionPreview({ version }: { version: DocumentVersion }) {
  const editor = useEditor({
    extensions,
    ...editorContent(version.content),
    editable: false,
    editorProps: { attributes: { class: 'doc-page', 'aria-label': 'Sürüm önizlemesi' } },
  });
  return <EditorContent editor={editor} />;
}
