import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { EditorContent, useEditor, useEditorState } from '@tiptap/react';
import type { Editor as TiptapEditor } from '@tiptap/core';
import { parseBackup } from '@hurriyet/core/backup';
import {
  DEFAULT_TITLE,
  type DocumentVersion,
  type WritingDocument,
} from '@hurriyet/core/document';
import type { Change } from '@hurriyet/core/library';
import { linters } from '@hurriyet/core/linters';
import { DocumentSession, type SaveState } from '@hurriyet/core/session';
import { DocumentSidebar } from '../editor/DocumentSidebar';
import { editorContent } from '../editor/content';
import { extensions } from '../editor/extensions';
import { FindPanel } from '../editor/FindPanel';
import { Icon } from '../editor/Icon';
import { key } from '../editor/keys';
import { LinkPanel } from '../editor/LinkPanel';
import { Menu } from '../editor/Menu';
import { Notice, type NoticeContent } from '../editor/Notice';
import { SidePanel } from '../editor/SidePanel';
import { takeSnapshot } from '../editor/snapshot';
import { ImageTools, TableTools, Toolbar } from '../editor/Toolbar';
import { toLintDocument } from '../editor/lintDocument';
import { isNarrow, useDocumentList, type DocumentList } from '../editor/useDocumentList';
import { useLinters } from '../editor/useLinters';
import { VersionPreview } from '../editor/VersionPreview';
import { exporters, importers, importFile } from '../formats';
import { withMarkdown } from '../formats/markdown';
import { download, readAsDataUrl } from '../lib/files';
import { library, openLast, rememberOpen, requestPersistence } from '../storage/library';

type Panel = 'lint' | 'history' | 'outline' | 'find' | 'link' | 'shortcuts' | null;

const SAVE_LABELS: Record<SaveState, string> = {
  saved: 'Kaydedildi',
  saving: 'Kaydediliyor',
  failed: 'Kaydedilemedi',
};

const ZOOMS = [50, 75, 100, 125, 150, 200];

const SHORTCUTS = [
  ['Kaydet', 'Mod+S'],
  ['Kaydet', 'Mod+Enter'],
  ['Geri al', 'Mod+Z'],
  ['Yinele', 'Mod+Shift+Z'],
  ['Bul ve değiştir', 'Mod+F'],
  ['Yazdır / PDF', 'Mod+P'],
  ['Kalın', 'Mod+B'],
  ['İtalik', 'Mod+I'],
  ['Altı çizili', 'Mod+U'],
  ['Üstü çizili', 'Mod+Shift+S'],
  ['Bağlantı', 'Mod+K'],
  ['Biçimi temizle', 'Mod+\\'],
  ['Başlık 1–5', 'Mod+Alt+1…5'],
  ['Normal metin', 'Mod+Alt+0'],
  ['Numaralı liste', 'Mod+Shift+7'],
  ['Madde listesi', 'Mod+Shift+8'],
  ['Yapılacaklar listesi', 'Mod+Shift+9'],
  ['Sola / ortaya / sağa / iki yana', 'Mod+Shift+L / E / R / J'],
  ['Girintiyi artır', 'Tab'],
  ['Girintiyi azalt', 'Shift+Tab'],
  ['Biçimsiz yapıştır', 'Mod+Shift+V'],
];

export function Editor() {
  const [open, setOpen] = useState<{ document: WritingDocument; key: number } | null>(null);
  const [failed, setFailed] = useState(false);
  const [notice, setNotice] = useState<NoticeContent | null>(null);
  const list = useDocumentList();

  const show = useCallback((document: WritingDocument) => {
    rememberOpen(document.id);
    setOpen((current) => ({ document, key: (current?.key ?? 0) + 1 }));
  }, []);

  useEffect(() => {
    requestPersistence();
    openLast().then(show, () => setFailed(true));
  }, [show]);

  if (failed) {
    return (
      <p className="page">
        Yazı açılamadı. Tarayıcının site verisi iznini kontrol edip sayfayı yenileyin.
      </p>
    );
  }
  if (!open) {
    return (
      <p className="page">
        Yazı açılıyor… Uzun sürerse bu sitenin açık olduğu diğer sekmeleri kapatıp sayfayı
        yenileyin.
      </p>
    );
  }
  return (
    <DocumentEditor
      key={open.key}
      initial={open.document}
      onOpen={show}
      list={list}
      notice={notice}
      setNotice={setNotice}
    />
  );
}

function imageFiles(data: DataTransfer | null): File[] {
  return [...(data?.files ?? [])].filter((file) => file.type.startsWith('image/'));
}

interface DocumentEditorProps {
  initial: WritingDocument;
  onOpen: (document: WritingDocument) => void;
  list: DocumentList;
  notice: NoticeContent | null;
  setNotice: (notice: NoticeContent | null) => void;
}

function DocumentEditor({ initial, onOpen, list, notice, setNotice }: DocumentEditorProps) {
  const [title, setTitle] = useState(initial.title);
  const [saveState, setSaveState] = useState<SaveState>('saved');
  const [panel, setPanel] = useState<Panel>(null);
  const [zoom, setZoom] = useState(100);
  const [versions, setVersions] = useState<DocumentVersion[]>([]);
  const [preview, setPreview] = useState<DocumentVersion | null>(null);
  const [currentId, setCurrentId] = useState(initial.id);
  const fileInput = useRef<HTMLInputElement>(null);
  const imageInput = useRef<HTMLInputElement>(null);
  const backupInput = useRef<HTMLInputElement>(null);

  const [session] = useState(
    () =>
      new DocumentSession(library, initial, (next, document) => {
        setSaveState(next);
        setCurrentId((id) => {
          if (id === document.id) return id;
          rememberOpen(document.id);
          setTitle(document.title);
          setNotice({
            text: 'Bu yazı başka bir sekmede değişti. Buradaki hâli ayrı bir kopya olarak kaydedildi.',
          });
          return document.id;
        });
      })
  );
  const save = (change?: Change, forceVersion?: boolean) => session.save(change, forceVersion);

  const insertImages = async (target: TiptapEditor, files: File[], position?: number) => {
    for (const file of files) {
      const nodes = [
        {
          type: 'image',
          attrs: { src: await readAsDataUrl(file), alt: file.name.replace(/\.[^.]+$/, '') },
        },
        { type: 'paragraph' },
      ];
      if (position === undefined) target.chain().focus().insertContent(nodes).run();
      else target.chain().focus().insertContentAt(position, nodes).run();
    }
  };

  const editor = useEditor({
    extensions,
    ...editorContent(initial.content),
    editorProps: {
      attributes: {
        class: 'doc-page',
        'aria-label': 'Doküman metni',
        spellcheck: 'true',
      },
      handlePaste: (_view, event) => {
        const files = imageFiles(event.clipboardData);
        if (!files.length || event.clipboardData?.getData('text/html')) return false;
        void insertImages(editor, files);
        return true;
      },
      handleDrop: (view, event, _slice, moved) => {
        const files = imageFiles(event.dataTransfer);
        if (moved || !files.length) return false;
        event.preventDefault();
        const position = view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos;
        void insertImages(editor, files, position);
        return true;
      },
    },
    onUpdate: ({ editor }) => void save({ content: { html: editor.getHTML() } }),
  });

  const state = useEditorState({ editor, selector: ({ editor }) => takeSnapshot(editor) });
  const chain = () => editor.chain().focus();

  const { enabled, toggle } = useLinters();
  const lintDocument = useMemo(
    () => (enabled.length ? toLintDocument(state.doc) : null),
    [enabled, state.doc]
  );
  const ignore = initial.meta.apa_ignore;
  const reports = useMemo(() => {
    if (!lintDocument) return [];
    const input = { ...lintDocument, ignore: Array.isArray(ignore) ? ignore : [] };
    return enabled.map((linter) => {
      const issues = linter.lint(input);
      const errors = issues.filter((issue) => issue.severity === 'error').length;
      return { linter, issues, errors };
    });
  }, [lintDocument, enabled, ignore]);

  const headings = useMemo(() => {
    const list: { text: string; level: number; pos: number }[] = [];
    state.doc.descendants((node, pos) => {
      if (node.type.name === 'heading' && node.textContent.trim()) {
        list.push({ text: node.textContent, level: node.attrs.level, pos: pos + 1 });
      }
      return !node.isTextblock;
    });
    return list;
  }, [state.doc]);

  useEffect(() => {
    const previous = document.title;
    document.title = title;
    return () => {
      document.title = previous;
    };
  }, [title]);

  const { reload } = list;
  useEffect(() => {
    if (!list.open || saveState !== 'saved') return;
    const timer = setTimeout(() => {
      reload().catch(() => setNotice({ text: 'Yazılar okunamadı.', failed: true }));
    }, 300);
    return () => clearTimeout(timer);
  }, [list.open, saveState, currentId, reload, setNotice]);

  const showPanel = (next: Panel) => {
    setPreview(null);
    setPanel(next);
  };
  const togglePanel = (next: Panel) => showPanel(panel === next ? null : next);
  const closePreview = () => {
    setPreview(null);
    requestAnimationFrame(() => editor.commands.focus(null, { scrollIntoView: false }));
  };
  const closeNotice = useCallback(() => setNotice(null), [setNotice]);

  const saveNow = async () => {
    if (!(await save({}, true))) return;
    setNotice(null);
    if (panel === 'history') setVersions(await library.versions(session.document.id));
  };

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && preview) {
        event.preventDefault();
        closePreview();
        return;
      }
      if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) return;
      const actions: Record<string, () => void> = {
        s: () => void saveNow(),
        enter: () => void saveNow(),
        f: () => showPanel('find'),
        k: () => showPanel('link'),
      };
      const action = actions[event.key.toLowerCase()];
      if (!action) return;
      event.preventDefault();
      event.stopPropagation();
      action();
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  });

  const changeTitle = (next: string) => {
    setTitle(next);
    void save({ title: next });
  };

  const attempt = async (action: () => Promise<void>, failure: string) => {
    setNotice(null);
    try {
      await action();
    } catch {
      setNotice({ text: failure, failed: true });
    }
  };

  const showHistory = () =>
    attempt(async () => {
      if (panel !== 'history') {
        await save({}, true);
        setVersions(await library.versions(session.document.id));
      }
      togglePanel('history');
    }, 'Geçmiş açılamadı.');

  const restore = (version: DocumentVersion) =>
    attempt(async () => {
      if (!(await save({}, true))) return;
      setPreview(null);
      setTitle(version.title);
      const { content, contentType } = editorContent(version.content);
      editor.commands.setContent(content, { contentType, emitUpdate: false });
      const { title, content: saved, meta } = version;
      await save({ title, content: saved, meta }, true);
      setVersions(await library.versions(session.document.id));
    }, 'Sürüm geri yüklenemedi.');

  const switchTo = (load: () => Promise<WritingDocument | undefined>, failure: string) =>
    attempt(async () => {
      if (!(await save())) throw new Error('unsaved');
      const next = await load();
      if (!next) throw new Error('missing');
      onOpen(next);
    }, failure);

  const newDocument = () => {
    if (isNarrow()) list.close();
    return switchTo(() => library.create(), 'Yeni yazı açılamadı.');
  };

  const openDocument = (id: string) => {
    if (isNarrow()) list.close();
    if (id === currentId) closePreview();
    else void switchTo(() => library.open(id), 'Yazı açılamadı.');
  };

  const remove = (document: WritingDocument) =>
    attempt(async () => {
      const isOpen = document.id === session.document.id;
      if (isOpen && !(await save({}, true))) throw new Error('unsaved');
      // Saving can move the text to a copy with another id.
      const { id, title } = isOpen ? session.document : document;
      await library.moveToTrash(id);
      if (isOpen) onOpen(await openLast());
      await reload();
      setNotice({
        text: `“${title || DEFAULT_TITLE}” çöp kutusuna taşındı.`,
        trashed: { id, wasOpen: isOpen },
      });
    }, 'Yazı silinemedi.');

  const putBack = (id: string) =>
    attempt(async () => {
      await library.restoreFromTrash(id);
      await reload();
    }, 'Yazı geri alınamadı.');

  const undoTrash = ({ id, wasOpen }: { id: string; wasOpen: boolean }) =>
    wasOpen
      ? switchTo(async () => {
          await library.restoreFromTrash(id);
          return library.open(id);
        }, 'Yazı geri alınamadı.')
      : putBack(id);

  const purge = (document: WritingDocument) =>
    attempt(async () => {
      if (!window.confirm(`“${document.title}” ve geçmişi kalıcı olarak silinsin mi?`)) return;
      await library.purge(document.id);
      await reload();
    }, 'Yazı silinemedi.');

  const downloadBackup = () =>
    attempt(async () => {
      if (!(await save({}, true))) throw new Error('unsaved');
      const backup = await library.exportBackup(withMarkdown);
      const date = new Date().toISOString().slice(0, 10);
      download(
        `hurriyet-yedek-${date}.json`,
        new Blob([JSON.stringify(backup)], { type: 'application/json' })
      );
    }, 'Yedek alınamadı.');

  const openBackup = (file: File) =>
    attempt(async () => {
      if (!(await save({}, true))) throw new Error('unsaved');
      const { added, updated, unchanged } = await library.importBackup(
        parseBackup(await file.text())
      );
      await reload();
      const text = `Yedek açıldı: ${added} yeni, ${updated} güncellenen, ${unchanged} aynı kalan yazı.`;
      const current = await library.open(session.document.id);
      if (!current || current.revision !== session.document.revision) {
        onOpen(current ?? (await openLast()));
      }
      setNotice({ text });
    }, 'Yedek açılamadı. Dosya bozuk olabilir.');

  const name = title.trim() || DEFAULT_TITLE;

  const exportWith = (exporter: (typeof exporters)[number]) =>
    attempt(async () => {
      const { meta } = session.document;
      const file = await exporter.export({ title: name, content: editor.getJSON(), meta });
      download(file.fileName, file.blob);
      if (file.note) setNotice({ text: file.note });
    }, 'Dosya oluşturulamadı.');

  const lineHeights = ['1', '1.15', '1.5', '2'];

  return (
    <div className="editor">
      {list.open && (
        <DocumentSidebar
          list={list}
          currentId={currentId}
          onNew={newDocument}
          onOpen={openDocument}
          onRemove={remove}
          onPutBack={putBack}
          onPurge={purge}
        />
      )}
      <div className="editor-main">
        <div className="editor-bar no-print">
          <div className="editor-row">
            <button
              type="button"
              className="icon-button"
              title="Yazı listesi"
              aria-label="Yazı listesi"
              aria-pressed={list.open}
              onClick={list.toggle}
            >
              <Icon name="sidebar" />
            </button>
            <input
              className="editor-title"
              aria-label="Doküman başlığı"
              value={preview ? preview.title : title}
              readOnly={!!preview}
              onChange={(e) => changeTitle(e.target.value)}
              onFocus={(e) => e.target.select()}
              onBlur={() => !preview && !title.trim() && changeTitle(DEFAULT_TITLE)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') editor.commands.focus();
              }}
            />
            <span className="editor-status">
              {reports.map(({ linter, issues, errors }) => (
                <button
                  key={linter.id}
                  type="button"
                  className="outlined"
                  aria-expanded={panel === 'lint'}
                  onClick={() => togglePanel('lint')}
                >
                  {linter.name}: {errors} hata, {issues.length - errors} uyarı
                </button>
              ))}
              <span>
                {state.selectedWords ? `${state.selectedWords}/` : ''}
                {state.words} kelime ·{' '}
                <span role="status" className={saveState === 'failed' ? 'failed' : undefined}>
                  {SAVE_LABELS[saveState]}
                </span>
              </span>
              <button
                type="button"
                className="icon-button"
                title="Değişiklik geçmişi"
                aria-label="Değişiklik geçmişi"
                aria-pressed={panel === 'history'}
                onClick={showHistory}
              >
                <Icon name="clock" />
              </button>
            </span>
          </div>
          {!preview && (
            <>
              <div className="editor-menus" role="group" aria-label="Menüler">
                <Menu
                  label="Dosya"
                  items={[
                    { label: 'Yeni yazı', run: newDocument },
                    { label: 'Yazılarım', checked: list.open, run: list.toggle },
                    { label: 'Dosya aç (.md, .docx)', run: () => fileInput.current?.click() },
                    {
                      label: 'Kopyasını oluştur',
                      run: () =>
                        switchTo(() => {
                          const { content, meta } = session.document;
                          return library.create({ title: `${name} (kopya)`, content, meta });
                        }, 'Kopya oluşturulamadı.'),
                    },
                    '-',
                    { label: 'Kaydet', shortcut: key('Mod+S'), run: () => void saveNow() },
                    { label: 'Değişiklik geçmişi', run: showHistory },
                    '-',
                    ...exporters.map((exporter) => ({
                      label: exporter.label,
                      run: () => exportWith(exporter),
                    })),
                    { label: 'Yazdır / PDF', shortcut: key('Mod+P'), run: () => window.print() },
                    '-',
                    { label: 'Tüm yazıları yedekle', run: downloadBackup },
                    { label: 'Yedek aç', run: () => backupInput.current?.click() },
                    '-',
                    { label: 'Çöp kutusuna taşı', run: () => remove(session.document) },
                  ]}
                />
                <Menu
                  label="Düzenle"
                  items={[
                    {
                      label: 'Geri al',
                      shortcut: key('Mod+Z'),
                      disabled: !state.canUndo,
                      run: () => chain().undo().run(),
                    },
                    {
                      label: 'Yinele',
                      shortcut: key('Mod+Shift+Z'),
                      disabled: !state.canRedo,
                      run: () => chain().redo().run(),
                    },
                    '-',
                    { label: 'Tümünü seç', shortcut: key('Mod+A'), run: () => chain().selectAll().run() },
                    { label: 'Bul ve değiştir', shortcut: key('Mod+F'), run: () => showPanel('find') },
                  ]}
                />
                <Menu
                  label="Görünüm"
                  items={[
                    { label: 'Belge ana hattı', checked: panel === 'outline', run: () => togglePanel('outline') },
                    { label: 'Klavye kısayolları', checked: panel === 'shortcuts', run: () => togglePanel('shortcuts') },
                    '-',
                    ...ZOOMS.map((value) => ({
                      label: `%${value}`,
                      checked: zoom === value,
                      run: () => setZoom(value),
                    })),
                  ]}
                />
                <Menu
                  label="Ekle"
                  items={[
                    { label: 'Bağlantı', shortcut: key('Mod+K'), run: () => showPanel('link') },
                    { label: 'Görsel', run: () => imageInput.current?.click() },
                    {
                      label: 'Tablo (3 × 3)',
                      run: () => chain().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run(),
                    },
                    '-',
                    { label: 'Yatay çizgi', run: () => chain().setHorizontalRule().run() },
                    { label: 'Sayfa sonu', run: () => chain().setPageBreak().run() },
                  ]}
                />
                <Menu
                  label="Biçim"
                  items={[
                    { label: 'Üst simge', checked: state.superscript, run: () => chain().unsetSubscript().toggleSuperscript().run() },
                    { label: 'Alt simge', checked: state.subscript, run: () => chain().unsetSuperscript().toggleSubscript().run() },
                    { label: 'Vurguyu kaldır', run: () => chain().unsetHighlight().run() },
                    '-',
                    { label: 'Blok alıntı', checked: state.blockquote, run: () => chain().toggleBlockquote().run() },
                    { label: 'Kod', checked: state.code, run: () => chain().toggleCode().run() },
                    { label: 'Kod bloğu', checked: state.codeBlock, run: () => chain().toggleCodeBlock().run() },
                    '-',
                    {
                      label: 'İlk satır girintisi',
                      checked: state.indentStyle === 'first',
                      run: () => chain().setIndentStyle(state.indentStyle === 'first' ? null : 'first').run(),
                    },
                    {
                      label: 'Asılı girinti (kaynakça)',
                      checked: state.indentStyle === 'hanging',
                      run: () => chain().setIndentStyle(state.indentStyle === 'hanging' ? null : 'hanging').run(),
                    },
                    '-',
                    ...lineHeights.map((value) => ({
                      label: `Satır aralığı ${value.replace('.', ',')}`,
                      checked: state.lineHeight === value,
                      run: () => chain().setBlockLineHeight(state.lineHeight === value ? null : value).run(),
                    })),
                    '-',
                    { label: 'Biçimi temizle', shortcut: key('Mod+\\'), run: () => chain().unsetAllMarks().run() },
                  ]}
                />
                <Menu
                  label="Denetim"
                  items={linters.map((linter) => {
                    const checked = enabled.includes(linter);
                    return {
                      label: linter.name,
                      checked,
                      run: () => {
                        toggle(linter.id);
                        showPanel(checked ? null : 'lint');
                      },
                    };
                  })}
                />
              </div>
              <Toolbar
                editor={editor}
                state={state}
                onLink={() => togglePanel('link')}
                onImage={() => imageInput.current?.click()}
              />
              {panel === 'find' && (
                <FindPanel editor={editor} doc={state.doc} onClose={() => { setPanel(null); editor.commands.focus(); }} />
              )}
              {panel === 'link' && (
                <LinkPanel editor={editor} onClose={() => { setPanel(null); editor.commands.focus(); }} />
              )}
              {state.table && <TableTools editor={editor} />}
              {state.image && <ImageTools editor={editor} alt={state.imageAlt} />}
            </>
          )}
          {saveState === 'failed' ? (
            <Notice
              failed
              text="Yazı kaydedilemedi. Bu sekmeyi kapatmayın."
              action={{ label: 'Yeniden dene', run: () => void saveNow() }}
            />
          ) : (
            notice && (
              <Notice
                text={notice.text}
                failed={notice.failed}
                action={
                  notice.trashed && {
                    label: 'Geri al',
                    run: () => void undoTrash(notice.trashed!),
                  }
                }
                onClose={closeNotice}
              />
            )
          )}
          {preview && (
            <div className="notice">
              <Icon name="clock" />
              <span>Önizleme: {new Date(preview.savedAt).toLocaleString('tr-TR')}</span>
              <button type="button" className="primary" onClick={() => void restore(preview)}>
                Bu sürüme dön
              </button>
              <button type="button" className="outlined" onClick={closePreview}>
                Vazgeç
              </button>
            </div>
          )}
        </div>
        <div className="editor-body">
          <div className="editor-canvas" style={{ '--zoom': zoom / 100 } as React.CSSProperties}>
            <div hidden={!!preview}>
              <EditorContent editor={editor} />
            </div>
            {preview && <VersionPreview key={preview.id} version={preview} />}
          </div>
          {panel === 'lint' &&
            lintDocument &&
            reports.map(({ linter, issues }) => (
              <SidePanel key={linter.id} title={`${linter.name} denetimi`} onClose={() => setPanel(null)}>
                {issues.length === 0 ? (
                  <p>Sorun bulunamadı.</p>
                ) : (
                  <ul>
                    {issues.map((issue, i) => (
                      <li key={i}>
                        <button
                          type="button"
                          onClick={() =>
                            chain().setTextSelection(lintDocument.locate(issue)).scrollIntoView().run()
                          }
                        >
                          <b>{issue.severity === 'error' ? 'Hata' : 'Uyarı'}:</b> {issue.message}
                          <span>{issue.excerpt}</span>
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
                {linter.hint && <p className="editor-hint">{linter.hint}</p>}
              </SidePanel>
            ))}
          {panel === 'history' && (
            <SidePanel title="Değişiklik geçmişi" onClose={() => showPanel(null)}>
              {versions.length === 0 ? (
                <p>Henüz kayıtlı sürüm yok.</p>
              ) : (
                <ul>
                  {versions.map((version) => (
                    <li key={version.id}>
                      <button
                        type="button"
                        aria-current={version.id === preview?.id || undefined}
                        onClick={() => setPreview(version)}
                      >
                        {new Date(version.savedAt).toLocaleString('tr-TR')}
                        <span>{version.title}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
              <p className="editor-hint">
                Önizlemek için bir sürüme tıklayın. Geri dönerseniz şimdiki hâl de geçmişte kalır.
              </p>
            </SidePanel>
          )}
          {panel === 'outline' && (
            <SidePanel title="Belge ana hattı" onClose={() => setPanel(null)}>
              {headings.length === 0 ? (
                <p>Başlık eklediğinizde burada görünür.</p>
              ) : (
                <ul>
                  {headings.map((heading) => (
                    <li key={heading.pos} style={{ paddingLeft: (heading.level - 1) * 16 }}>
                      <button
                        type="button"
                        onClick={() => chain().setTextSelection(heading.pos).scrollIntoView().run()}
                      >
                        {heading.text}
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </SidePanel>
          )}
          {panel === 'shortcuts' && (
            <SidePanel title="Klavye kısayolları" onClose={() => setPanel(null)}>
              <dl className="shortcuts">
                {SHORTCUTS.map(([label, keys]) => (
                  <div key={keys}>
                    <dt>{label}</dt>
                    <dd>
                      <kbd>{key(keys)}</kbd>
                    </dd>
                  </div>
                ))}
              </dl>
              <p className="editor-hint">{state.characters} karakter</p>
            </SidePanel>
          )}
        </div>
      </div>
      <input
        ref={fileInput}
        type="file"
        hidden
        accept={importers.flatMap(({ extensions }) => extensions).join(',')}
        aria-label="Dosya aç"
        onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = '';
          if (file) {
            void switchTo(
              async () => library.create(await importFile(file)),
              'Dosya açılamadı. Yalnızca .md ve .docx desteklenir.'
            );
          }
        }}
      />
      <input
        ref={backupInput}
        type="file"
        hidden
        accept=".json"
        aria-label="Yedek seç"
        onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = '';
          if (file) void openBackup(file);
        }}
      />
      <input
        ref={imageInput}
        type="file"
        hidden
        multiple
        accept="image/png,image/jpeg,image/gif,image/webp"
        aria-label="Görsel seç"
        onChange={(e) => {
          const files = [...(e.target.files ?? [])];
          e.target.value = '';
          void attempt(() => insertImages(editor, files), 'Görsel eklenemedi.');
        }}
      />
    </div>
  );
}
