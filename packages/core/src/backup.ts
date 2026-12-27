import type { Content, DocumentVersion, WritingDocument } from './document.ts';

/** The file both apps read and write to move documents between them. */
export interface Backup {
  format: 'hurriyet-backup';
  version: 1;
  exportedAt: number;
  documents: WritingDocument[];
  versions: DocumentVersion[];
}

export function createBackup(
  documents: WritingDocument[],
  versions: DocumentVersion[],
  now = Date.now()
): Backup {
  return { format: 'hurriyet-backup', version: 1, exportedAt: now, documents, versions };
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isContent(value: unknown): value is Content {
  return (
    isObject(value) &&
    (typeof value.html === 'string' || typeof value.markdown === 'string') &&
    ['undefined', 'string'].includes(typeof value.html) &&
    ['undefined', 'string'].includes(typeof value.markdown)
  );
}

function hasText(value: unknown): value is Record<string, unknown> {
  return (
    isObject(value) &&
    typeof value.id === 'string' &&
    typeof value.title === 'string' &&
    isContent(value.content) &&
    isObject(value.meta)
  );
}

export function parseBackup(raw: string): Backup {
  const data: unknown = JSON.parse(raw);
  if (!isObject(data) || data.format !== 'hurriyet-backup' || data.version !== 1) {
    throw new Error('Not a supported backup');
  }
  const { documents, versions } = data;
  const valid =
    Array.isArray(documents) &&
    Array.isArray(versions) &&
    documents.every(
      (item) =>
        hasText(item) &&
        [item.revision, item.createdAt, item.updatedAt].every(Number.isSafeInteger) &&
        (item.deletedAt === null || Number.isSafeInteger(item.deletedAt))
    ) &&
    versions.every(
      (item) =>
        hasText(item) && typeof item.documentId === 'string' && Number.isSafeInteger(item.savedAt)
    );
  if (!valid) throw new Error('Damaged backup');
  return data as unknown as Backup;
}
