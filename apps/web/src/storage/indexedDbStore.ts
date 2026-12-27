import type { DocumentVersion, WritingDocument } from '@hurriyet/core/document';
import { assertNoConflict, type DocumentStore } from '@hurriyet/core/storage';
import { openDB, type DBSchema, type IDBPDatabase, type IDBPTransaction } from 'idb';

interface LibraryDb extends DBSchema {
  documents: { key: string; value: WritingDocument };
  documentVersions: {
    key: string;
    value: DocumentVersion;
    indexes: { documentId: string };
  };
}

type Upgrade = IDBPTransaction<unknown, string[], 'versionchange'>;

/** Moves the drafts of schema versions 1 and 2 into the current stores. */
async function migrateDrafts(tx: Upgrade, now: number) {
  const documents = tx.objectStore('documents');
  const versions = tx.objectStore('documentVersions');
  const drafts = tx.objectStore('drafts');
  for (const key of await drafts.getAllKeys()) {
    const { title, content, meta = {}, updatedAt = now } = await drafts.get(key);
    const document: WritingDocument = {
      id: String(key),
      title,
      content: { html: content },
      meta,
      revision: 1,
      createdAt: updatedAt,
      updatedAt,
      deletedAt: null,
    };
    await documents.put(document);
  }
  for (const old of await tx.objectStore('versions').getAll()) {
    const documentId = old.draftId ?? 'current';
    const version: DocumentVersion = {
      id: `${documentId}-${old.id}`,
      documentId,
      title: old.title,
      content: { html: old.content },
      meta: old.meta ?? {},
      savedAt: old.savedAt,
    };
    await versions.put(version);
  }
}

export class IndexedDbStore implements DocumentStore {
  readonly #name: string;
  #connection: Promise<IDBPDatabase<LibraryDb>> | undefined;

  constructor(name = 'hurriyet-editor') {
    this.#name = name;
  }

  #db() {
    this.#connection ??= openDB<LibraryDb>(this.#name, 3, {
      async upgrade(database, oldVersion, _newVersion, tx) {
        database.createObjectStore('documents', { keyPath: 'id' });
        database
          .createObjectStore('documentVersions', { keyPath: 'id' })
          .createIndex('documentId', 'documentId');
        if (oldVersion === 0) return;
        await migrateDrafts(tx as unknown as Upgrade, Date.now());
        const old = database as unknown as IDBPDatabase;
        old.deleteObjectStore('drafts');
        old.deleteObjectStore('versions');
      },
      blocking: (_current, _blocked, event) => {
        (event.target as IDBDatabase).close();
        this.#connection = undefined;
      },
      terminated: () => {
        this.#connection = undefined;
      },
    }).catch((error) => {
      this.#connection = undefined;
      throw error;
    });
    return this.#connection;
  }

  async list() {
    return (await this.#db()).getAll('documents');
  }

  async get(id: string) {
    return (await this.#db()).get('documents', id);
  }

  async put(document: WritingDocument, version?: DocumentVersion) {
    const tx = (await this.#db()).transaction(['documents', 'documentVersions'], 'readwrite');
    const documents = tx.objectStore('documents');
    assertNoConflict(await documents.get(document.id), document);
    await documents.put(document);
    if (version) await tx.objectStore('documentVersions').put(version);
    await tx.done;
  }

  async purge(id: string) {
    const tx = (await this.#db()).transaction(['documents', 'documentVersions'], 'readwrite');
    await tx.objectStore('documents').delete(id);
    const versions = tx.objectStore('documentVersions');
    for (const key of await versions.index('documentId').getAllKeys(id)) await versions.delete(key);
    await tx.done;
  }

  async versions(documentId: string) {
    const versions = await (
      await this.#db()
    ).getAllFromIndex('documentVersions', 'documentId', documentId);
    return versions.sort((a, b) => b.savedAt - a.savedAt);
  }

  async addVersions(versions: DocumentVersion[]) {
    const tx = (await this.#db()).transaction('documentVersions', 'readwrite');
    for (const version of versions) await tx.store.put(version);
    await tx.done;
  }

  async deleteVersions(ids: string[]) {
    const tx = (await this.#db()).transaction('documentVersions', 'readwrite');
    for (const id of ids) await tx.store.delete(id);
    await tx.done;
  }
}
