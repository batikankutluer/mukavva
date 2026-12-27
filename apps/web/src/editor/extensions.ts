import { Extension, mergeAttributes, Node } from '@tiptap/core';
import { Highlight } from '@tiptap/extension-highlight';
import { Image } from '@tiptap/extension-image';
import { TaskItem, TaskList } from '@tiptap/extension-list';
import { Subscript } from '@tiptap/extension-subscript';
import { Superscript } from '@tiptap/extension-superscript';
import { TableKit } from '@tiptap/extension-table';
import { TextAlign } from '@tiptap/extension-text-align';
import { TextStyleKit } from '@tiptap/extension-text-style';
import { Placeholder } from '@tiptap/extensions';
import { Markdown } from '@tiptap/markdown';
import StarterKit from '@tiptap/starter-kit';
import { Search } from './search';

export type IndentStyle = 'first' | 'hanging' | null;

declare module '@tiptap/core' {
  interface Commands<ReturnType> {
    blockFormat: {
      changeIndent: (delta: number) => ReturnType;
      setIndentStyle: (style: IndentStyle) => ReturnType;
      setBlockLineHeight: (lineHeight: string | null) => ReturnType;
    };
    pageBreak: { setPageBreak: () => ReturnType };
  }
}

const BLOCKS = ['paragraph', 'heading'];
const MAX_INDENT = 8;
/** Half an inch, the APA paragraph indent. */
export const INDENT_PT = 36;

const BlockFormat = Extension.create({
  name: 'blockFormat',
  priority: 50,
  addGlobalAttributes() {
    return [
      {
        types: BLOCKS,
        attributes: {
          indent: {
            default: 0,
            parseHTML: (element) => Number(element.dataset.indent ?? 0),
            renderHTML: ({ indent }) =>
              indent
                ? { 'data-indent': indent, style: `margin-left: ${indent * INDENT_PT}pt` }
                : {},
          },
          indentStyle: {
            default: null,
            parseHTML: (element) => element.dataset.indentStyle ?? null,
            renderHTML: ({ indentStyle }) =>
              indentStyle ? { 'data-indent-style': indentStyle } : {},
          },
          lineHeight: {
            default: null,
            parseHTML: (element) => element.style.lineHeight || null,
            renderHTML: ({ lineHeight }) =>
              lineHeight ? { style: `line-height: ${lineHeight}` } : {},
          },
        },
      },
    ];
  },
  addCommands() {
    const update =
      (attrs: Record<string, unknown>) =>
      ({ commands }: { commands: { updateAttributes: (type: string, attrs: Record<string, unknown>) => boolean } }) =>
        BLOCKS.map((type) => commands.updateAttributes(type, attrs)).some(Boolean);
    return {
      changeIndent:
        (delta) =>
        ({ tr, state, dispatch }) => {
          const { from, to } = state.selection;
          state.doc.nodesBetween(from, to, (node, pos) => {
            if (!BLOCKS.includes(node.type.name)) return;
            const indent = Math.min(MAX_INDENT, Math.max(0, node.attrs.indent + delta));
            if (dispatch) tr.setNodeAttribute(pos, 'indent', indent);
          });
          return true;
        },
      setIndentStyle: (indentStyle) => update({ indentStyle }),
      setBlockLineHeight: (lineHeight) => update({ lineHeight }),
    };
  },
  addKeyboardShortcuts() {
    return {
      Tab: () => this.editor.commands.changeIndent(1),
      'Shift-Tab': () => this.editor.commands.changeIndent(-1),
      'Mod-]': () => this.editor.commands.changeIndent(1),
      'Mod-[': () => this.editor.commands.changeIndent(-1),
      'Mod-\\': () => this.editor.commands.unsetAllMarks(),
    };
  },
});

const PageBreak = Node.create({
  name: 'pageBreak',
  group: 'block',
  atom: true,
  parseHTML() {
    return [{ tag: 'div[data-page-break]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['div', mergeAttributes(HTMLAttributes, { 'data-page-break': '' })];
  },
  addCommands() {
    return {
      setPageBreak:
        () =>
        ({ chain }) =>
          chain().insertContent([{ type: this.name }, { type: 'paragraph' }]).run(),
    };
  },
});

export const extensions = [
  StarterKit.configure({
    heading: { levels: [1, 2, 3, 4, 5] },
    link: { openOnClick: false, defaultProtocol: 'https' },
  }),
  TextStyleKit.configure({ lineHeight: false }),
  Highlight.configure({ multicolor: true }),
  Subscript,
  Superscript,
  TextAlign.configure({ types: BLOCKS }),
  TaskList,
  TaskItem.configure({ nested: true }),
  TableKit.configure({ table: { resizable: true } }),
  Image.configure({
    allowBase64: true,
    resize: { enabled: true, alwaysPreserveAspectRatio: true },
  }),
  Placeholder.configure({ placeholder: 'Yazmaya başlayın…' }),
  Markdown,
  BlockFormat,
  PageBreak,
  Search,
];
