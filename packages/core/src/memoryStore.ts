import type { DocumentVersion, WritingDocument } from './document.ts';
import { assertNoConflict, type DocumentStore } from './storage.ts';

export class MemoryStore implements DocumentStore {
  #documents = new Map<string, WritingDocument>();
  #versions = new Map<string, DocumentVersion>();

  async list() {
    return [...this.#documents.values()].map((item) => structuredClone(item));
  }

  async get(id: string) {
    return structuredClone(this.#documents.get(id));
  }

  async put(document: WritingDocument, version?: DocumentVersion) {
    assertNoConflict(this.#documents.get(document.id), document);
    this.#documents.set(document.id, structuredClone(document));
    if (version) this.#versions.set(version.id, structuredClone(version));
  }

  async purge(id: string) {
    this.#documents.delete(id);
    for (const version of this.#versions.values()) {
      if (version.documentId === id) this.#versions.delete(version.id);
    }
  }

  async versions(documentId: string) {
    return [...this.#versions.values()]
      .filter((version) => version.documentId === documentId)
      .sort((a, b) => b.savedAt - a.savedAt)
      .map((item) => structuredClone(item));
  }

  async addVersions(versions: DocumentVersion[]) {
    for (const version of versions) this.#versions.set(version.id, structuredClone(version));
  }

  async deleteVersions(ids: string[]) {
    for (const id of ids) this.#versions.delete(id);
  }
}
