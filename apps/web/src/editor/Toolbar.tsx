import type { ReactNode } from 'react';
import type { Editor } from '@tiptap/core';
import { Icon, type IconName } from './Icon';
import { key } from './keys';
import type { EditorSnapshot } from './snapshot';

const FONTS = ['Times New Roman', 'Arial', 'Calibri', 'Georgia', 'Courier New'];
const SIZES = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48];
const ALIGNMENTS = [
  { value: 'left', name: 'Sola hizala', shortcut: 'Mod+Shift+L' },
  { value: 'center', name: 'Ortala', shortcut: 'Mod+Shift+E' },
  { value: 'right', name: 'Sağa hizala', shortcut: 'Mod+Shift+R' },
  { value: 'justify', name: 'İki yana yasla', shortcut: 'Mod+Shift+J' },
] as const;

interface ToolbarProps {
  editor: Editor;
  state: EditorSnapshot;
  onLink: () => void;
  onImage: () => void;
}

interface Tool {
  icon: IconName;
  name: string;
  shortcut?: string;
  active?: boolean;
  disabled?: boolean;
  run: () => void;
}

const Group = ({ children }: { children: ReactNode }) => (
  <div className="tool-group">{children}</div>
);

export function Toolbar({ editor, state, onLink, onImage }: ToolbarProps) {
  const chain = () => editor.chain().focus();

  const history: Tool[] = [
    { icon: 'undo', name: 'Geri al', shortcut: 'Mod+Z', disabled: !state.canUndo, run: () => chain().undo().run() },
    { icon: 'redo', name: 'Yinele', shortcut: 'Mod+Shift+Z', disabled: !state.canRedo, run: () => chain().redo().run() },
  ];
  const marks: Tool[] = [
    { icon: 'bold', name: 'Kalın', shortcut: 'Mod+B', active: state.bold, run: () => chain().toggleBold().run() },
    { icon: 'italic', name: 'İtalik', shortcut: 'Mod+I', active: state.italic, run: () => chain().toggleItalic().run() },
    { icon: 'underline', name: 'Altı çizili', shortcut: 'Mod+U', active: state.underline, run: () => chain().toggleUnderline().run() },
    { icon: 'strike', name: 'Üstü çizili', shortcut: 'Mod+Shift+S', active: state.strike, run: () => chain().toggleStrike().run() },
  ];
  const alignments: Tool[] = ALIGNMENTS.map(({ value, name, shortcut }) => ({
    icon: value,
    name,
    shortcut,
    active: state.align === value,
    run: () => chain().setTextAlign(value).run(),
  }));
  const lists: Tool[] = [
    { icon: 'bulletList', name: 'Madde listesi', shortcut: 'Mod+Shift+8', active: state.bulletList, run: () => chain().toggleBulletList().run() },
    { icon: 'orderedList', name: 'Numaralı liste', shortcut: 'Mod+Shift+7', active: state.orderedList, run: () => chain().toggleOrderedList().run() },
    { icon: 'taskList', name: 'Yapılacaklar listesi', shortcut: 'Mod+Shift+9', active: state.taskList, run: () => chain().toggleTaskList().run() },
    { icon: 'outdent', name: 'Girintiyi azalt', shortcut: 'Shift+Tab', run: () => indent(-1) },
    { icon: 'indent', name: 'Girintiyi artır', shortcut: 'Tab', run: () => indent(1) },
  ];
  const inserts: Tool[] = [
    { icon: 'link', name: 'Bağlantı', shortcut: 'Mod+K', active: state.link, run: onLink },
    { icon: 'image', name: 'Görsel ekle', run: onImage },
  ];
  const clear: Tool = {
    icon: 'clear',
    name: 'Biçimi temizle',
    shortcut: 'Mod+\\',
    run: () => chain().unsetAllMarks().run(),
  };

  const indent = (delta: number) => {
    const item = editor.isActive('taskItem') ? 'taskItem' : 'listItem';
    if (!editor.isActive(item)) chain().changeIndent(delta).run();
    else if (delta > 0) chain().sinkListItem(item).run();
    else chain().liftListItem(item).run();
  };

  const button = (tool: Tool) => (
    <button
      key={tool.name}
      type="button"
      className="icon-button"
      title={tool.shortcut ? `${tool.name} (${key(tool.shortcut)})` : tool.name}
      aria-label={tool.name}
      aria-pressed={tool.active}
      disabled={tool.disabled}
      onMouseDown={(e) => e.preventDefault()}
      onClick={tool.run}
    >
      <Icon name={tool.icon} />
    </button>
  );

  const sizes = SIZES.includes(state.fontSize)
    ? SIZES
    : [...SIZES, state.fontSize].sort((a, b) => a - b);
  const fonts = FONTS.includes(state.fontFamily) ? FONTS : [...FONTS, state.fontFamily];

  return (
    <div className="editor-tools" role="toolbar" aria-label="Biçimlendirme">
      <Group>{history.map(button)}</Group>
      <Group>
        <select
          aria-label="Metin stili"
          value={state.level}
          onChange={(e) => {
            const level = Number(e.target.value);
            if (level) chain().setHeading({ level: level as 1 | 2 | 3 | 4 | 5 }).run();
            else chain().setParagraph().run();
          }}
        >
          <option value={0}>Normal metin</option>
          {[1, 2, 3, 4, 5].map((level) => (
            <option key={level} value={level}>
              Başlık {level}
            </option>
          ))}
        </select>
        <select
          aria-label="Yazı tipi"
          value={state.fontFamily}
          onChange={(e) => chain().setFontFamily(e.target.value).run()}
        >
          {fonts.map((font) => (
            <option key={font}>{font}</option>
          ))}
        </select>
        <select
          aria-label="Yazı boyutu"
          value={state.fontSize}
          onChange={(e) => chain().setFontSize(`${e.target.value}pt`).run()}
        >
          {sizes.map((size) => (
            <option key={size}>{size}</option>
          ))}
        </select>
      </Group>
      <Group>
        {marks.map(button)}
        <label title="Yazı rengi">
          A
          <input
            type="color"
            aria-label="Yazı rengi"
            value={state.color}
            onChange={(e) => editor.chain().setColor(e.target.value).run()}
          />
        </label>
        <label title="Vurgu rengi">
          <mark>A</mark>
          <input
            type="color"
            aria-label="Vurgu rengi"
            value={state.highlight}
            onChange={(e) => editor.chain().setHighlight({ color: e.target.value }).run()}
          />
        </label>
        {button(clear)}
      </Group>
      <Group>{alignments.map(button)}</Group>
      <Group>{lists.map(button)}</Group>
      <Group>{inserts.map(button)}</Group>
    </div>
  );
}

const TABLE_TOOLS = [
  ['Üste satır', 'addRowBefore'],
  ['Alta satır', 'addRowAfter'],
  ['Sola sütun', 'addColumnBefore'],
  ['Sağa sütun', 'addColumnAfter'],
  ['Satırı sil', 'deleteRow'],
  ['Sütunu sil', 'deleteColumn'],
  ['Hücreleri birleştir/ayır', 'mergeOrSplit'],
  ['Başlık satırı', 'toggleHeaderRow'],
  ['Tabloyu sil', 'deleteTable'],
] as const;

export function TableTools({ editor }: { editor: Editor }) {
  return (
    <div className="editor-row" role="toolbar" aria-label="Tablo">
      {TABLE_TOOLS.map(([label, command]) => (
        <button
          key={command}
          type="button"
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor.chain().focus()[command]().run()}
        >
          {label}
        </button>
      ))}
    </div>
  );
}

export function ImageTools({ editor, alt }: { editor: Editor; alt: string }) {
  return (
    <div className="editor-row" role="group" aria-label="Görsel">
      <input
        aria-label="Görsel açıklaması"
        placeholder="Görsel açıklaması"
        value={alt}
        onChange={(e) => editor.commands.updateAttributes('image', { alt: e.target.value })}
      />
      <button type="button" onClick={() => editor.chain().focus().deleteSelection().run()}>
        Görseli sil
      </button>
    </div>
  );
}
