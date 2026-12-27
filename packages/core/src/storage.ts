import type { DocumentVersion, WritingDocument } from './document.ts';

/**
 * Owns the stored documents. Implement it to add a storage backend; the
 * contract is checked by `tests/storeContract.ts`.
 */
export interface DocumentStore {
  list(): Promise<WritingDocument[]>;
  get(id: string): Promise<WritingDocument | undefined>;
  /**
   * Writes the document, and the version if given, in one transaction.
   * Rejects with `ConflictError` unless the stored revision is
   * `document.revision - 1`, where a missing document counts as 0.
   */
  put(document: WritingDocument, version?: DocumentVersion): Promise<void>;
  /** Removes the document and its versions for good. */
  purge(id: string): Promise<void>;
  /** Newest first. */
  versions(documentId: string): Promise<DocumentVersion[]>;
  addVersions(versions: DocumentVersion[]): Promise<void>;
  deleteVersions(ids: string[]): Promise<void>;
}

export class ConflictError extends Error {
  constructor(id: string) {
    super(`Document ${id} was changed elsewhere`);
    this.name = 'ConflictError';
  }
}

export function assertNoConflict(
  stored: WritingDocument | undefined,
  next: WritingDocument
): void {
  if ((stored?.revision ?? 0) !== next.revision - 1) throw new ConflictError(next.id);
}
