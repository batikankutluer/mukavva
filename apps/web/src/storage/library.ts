import type { WritingDocument } from '@hurriyet/core/document';
import { DocumentLibrary } from '@hurriyet/core/library';
import { IndexedDbStore } from './indexedDbStore';

const LEGACY_KEY = 'hurriyet-draft';
const OPEN_KEY = 'hurriyet-open-draft';

/** The only place that picks a storage backend for the web app. */
export const library = new DocumentLibrary(new IndexedDbStore());

/** Asks the browser not to delete the documents when the disk is full. */
export function requestPersistence(): void {
  void navigator.storage?.persist?.().catch(() => undefined);
}

export function rememberOpen(id: string): void {
  localStorage.setItem(OPEN_KEY, id);
}

function readLegacyDraft() {
  try {
    const saved = JSON.parse(localStorage.getItem(LEGACY_KEY) ?? 'null');
    if (typeof saved?.title === 'string' && typeof saved?.content === 'string') {
      return { title: saved.title, content: { html: saved.content } };
    }
  } catch {
    return undefined;
  }
}

async function loadLast(): Promise<WritingDocument> {
  const last = await library.open(localStorage.getItem(OPEN_KEY) ?? '');
  if (last) return last;
  const legacy = readLegacyDraft();
  if (legacy) {
    const document = await library.create(legacy);
    localStorage.removeItem(LEGACY_KEY);
    return document;
  }
  return (await library.list())[0] ?? library.create();
}

let loading: Promise<WritingDocument> | undefined;

/** Overlapping calls share one result, so that only one first document is created. */
export function openLast(): Promise<WritingDocument> {
  loading ??= loadLast().finally(() => {
    loading = undefined;
  });
  return loading;
}
