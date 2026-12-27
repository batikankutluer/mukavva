import type { Editor } from '@tiptap/core';

const HEADING_SIZES = [20, 16, 13, 12, 12];

function toHex(color: string | undefined, fallback: string): string {
  if (!color) return fallback;
  if (/^#[0-9a-f]{6}$/i.test(color)) return color;
  const rgb = /^rgba?\((\d+),\s*(\d+),\s*(\d+)/.exec(color);
  if (!rgb) return fallback;
  return `#${rgb
    .slice(1)
    .map((part) => Number(part).toString(16).padStart(2, '0'))
    .join('')}`;
}

function toPoints(size: string | undefined, fallback: number): number {
  const match = /^([\d.]+)(pt|px)$/.exec(size ?? '');
  if (!match) return fallback;
  return Math.round(Number(match[1]) * (match[2] === 'px' ? 0.75 : 1) * 10) / 10;
}

export function takeSnapshot(editor: Editor) {
  const style = editor.getAttributes('textStyle');
  const level = [1, 2, 3, 4, 5].find((l) => editor.isActive('heading', { level: l })) ?? 0;
  const block = editor.getAttributes(level ? 'heading' : 'paragraph');
  const text = editor.getText();
  const { from, to, empty } = editor.state.selection;
  const count = (value: string) => value.split(/\s+/).filter(Boolean).length;
  return {
    doc: editor.state.doc,
    level,
    bold: editor.isActive('bold'),
    italic: editor.isActive('italic'),
    underline: editor.isActive('underline'),
    strike: editor.isActive('strike'),
    code: editor.isActive('code'),
    subscript: editor.isActive('subscript'),
    superscript: editor.isActive('superscript'),
    bulletList: editor.isActive('bulletList'),
    orderedList: editor.isActive('orderedList'),
    taskList: editor.isActive('taskList'),
    blockquote: editor.isActive('blockquote'),
    codeBlock: editor.isActive('codeBlock'),
    link: editor.isActive('link'),
    table: editor.isActive('table'),
    image: editor.isActive('image'),
    imageAlt: (editor.getAttributes('image').alt as string | null) ?? '',
    align: (block.textAlign as string | null) ?? 'left',
    indentStyle: (block.indentStyle as string | null) ?? null,
    lineHeight: (block.lineHeight as string | null) ?? null,
    fontFamily: ((style.fontFamily as string | null) || 'Times New Roman')
      .split(',')[0]
      .replace(/['"]/g, ''),
    fontSize: toPoints(style.fontSize, level ? HEADING_SIZES[level - 1] : 12),
    color: toHex(style.color, '#000000'),
    highlight: toHex(editor.getAttributes('highlight').color, '#ffff00'),
    canUndo: editor.can().undo(),
    canRedo: editor.can().redo(),
    words: count(text),
    characters: [...text.replace(/\n/g, '')].length,
    selectedWords: empty ? 0 : count(editor.state.doc.textBetween(from, to, ' ', ' ')),
  };
}

export type EditorSnapshot = ReturnType<typeof takeSnapshot>;
