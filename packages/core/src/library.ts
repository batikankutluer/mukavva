import { createBackup, type Backup } from './backup.ts';
import {
  createId,
  DEFAULT_TITLE,
  sameText,
  type Content,
  type DocumentVersion,
  type WritingDocument,
} from './document.ts';
import { ConflictError, type DocumentStore } from './storage.ts';

export interface VersionPolicy {
  /** Shortest time between two automatic versions, in milliseconds. */
  interval: number;
  /** Versions kept per document. */
  keep: number;
}

export interface NewDocument {
  title?: string;
  content?: Content;
  meta?: WritingDocument['meta'];
}

export type Change = Partial<Pick<WritingDocument, 'title' | 'content' | 'meta'>>;

export interface ImportResult {
  added: number;
  updated: number;
  unchanged: number;
}

const DEFAULT_POLICY: VersionPolicy = { interval: 2 * 60 * 1000, keep: 200 };

function toVersion(document: WritingDocument, savedAt: number): DocumentVersion {
  const { id, title, content, meta } = document;
  return { id: createId(savedAt), documentId: id, title, content, meta, savedAt };
}

/** Everything the apps do with documents, independent of where they are stored. */
export class DocumentLibrary {
  readonly #store: DocumentStore;
  readonly #policy: VersionPolicy;
  readonly #now: () => number;

  constructor(store: DocumentStore, policy = DEFAULT_POLICY, now: () => number = Date.now) {
    this.#store = store;
    this.#policy = policy;
    this.#now = now;
  }

  async list(): Promise<WritingDocument[]> {
    return this.#sorted((document) => document.deletedAt === null);
  }

  async trash(): Promise<WritingDocument[]> {
    return this.#sorted((document) => document.deletedAt !== null);
  }

  async #sorted(keep: (document: WritingDocument) => boolean) {
    const documents = await this.#store.list();
    return documents.filter(keep).sort((a, b) => b.updatedAt - a.updatedAt);
  }

  async open(id: string): Promise<WritingDocument | undefined> {
    const document = await this.#store.get(id);
    return document?.deletedAt === null ? document : undefined;
  }

  async create({ title = DEFAULT_TITLE, content = { html: '' }, meta = {} }: NewDocument = {}) {
    const now = this.#now();
    const document: WritingDocument = {
      id: createId(now),
      title,
      content,
      meta,
      revision: 1,
      createdAt: now,
      updatedAt: now,
      deletedAt: null,
    };
    await this.#store.put(document, toVersion(document, now));
    return document;
  }

  /**
   * Saves a change and adds a version when one is due. If the document was
   * changed elsewhere, the text is saved as a separate copy instead.
   */
  async save(document: WritingDocument, change: Change, forceVersion = false) {
    const now = this.#now();
    const next: WritingDocument = {
      ...document,
      ...change,
      revision: document.revision + 1,
      updatedAt: Object.keys(change).length ? now : document.updatedAt,
    };
    const versions = await this.#store.versions(document.id);
    const last = versions[0];
    const due = !last || forceVersion || now - last.savedAt >= this.#policy.interval;
    const version = due && !(last && sameText(last, next)) ? toVersion(next, now) : undefined;
    try {
      await this.#store.put(next, version);
    } catch (error) {
      if (!(error instanceof ConflictError)) throw error;
      const { title, content, meta } = next;
      return this.create({ title: `${title} (çakışan kopya)`, content, meta });
    }
    if (version) {
      const old = versions.slice(this.#policy.keep - 1).map((item) => item.id);
      if (old.length) await this.#store.deleteVersions(old);
    }
    return next;
  }

  versions(id: string): Promise<DocumentVersion[]> {
    return this.#store.versions(id);
  }

  async moveToTrash(id: string): Promise<void> {
    await this.#setDeleted(id, this.#now());
  }

  async restoreFromTrash(id: string): Promise<void> {
    await this.#setDeleted(id, null);
  }

  async #setDeleted(id: string, deletedAt: number | null) {
    const document = await this.#store.get(id);
    if (!document) return;
    await this.#store.put({ ...document, deletedAt, revision: document.revision + 1 });
  }

  /** Deletes a document for good, unless it was taken out of the trash meanwhile. */
  async purge(id: string): Promise<void> {
    const document = await this.#store.get(id);
    if (document && document.deletedAt === null) return;
    await this.#store.purge(id);
  }

  /** `convert` can add a form of the text that other clients read. */
  async exportBackup(convert = (content: Content) => content): Promise<Backup> {
    const documents = await this.#store.list();
    const versions = await Promise.all(documents.map(({ id }) => this.#store.versions(id)));
    const portable = <T extends { content: Content }>(item: T): T => ({
      ...item,
      content: convert(item.content),
    });
    return createBackup(documents.map(portable), versions.flat().map(portable), this.#now());
  }

  /**
   * Merges a backup. The newer text wins and the other one becomes a version.
   * What is already here stays in or out of the trash.
   */
  async importBackup(backup: Backup): Promise<ImportResult> {
    const result: ImportResult = { added: 0, updated: 0, unchanged: 0 };
    for (const incoming of backup.documents) {
      const stored = await this.#store.get(incoming.id);
      const newer = !!stored && incoming.updatedAt > stored.updatedAt;
      const addsFormatting =
        incoming.content.html !== undefined && stored?.content.html === undefined;
      if (!stored) {
        await this.#store.put({ ...incoming, revision: 1 });
        result.added++;
      } else if (sameText(stored, incoming) && !(newer && addsFormatting)) {
        result.unchanged++;
      } else if (newer) {
        await this.#store.put(
          { ...incoming, revision: stored.revision + 1, deletedAt: stored.deletedAt },
          toVersion(stored, stored.updatedAt)
        );
        result.updated++;
      } else {
        await this.#store.addVersions([toVersion(incoming, incoming.updatedAt)]);
        result.unchanged++;
      }
    }
    await this.#store.addVersions(backup.versions);
    return result;
  }
}
