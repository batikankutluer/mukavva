import type { WritingDocument } from './document.ts';
import type { Change, DocumentLibrary } from './library.ts';

export type SaveState = 'saved' | 'saving' | 'failed';

/** Saves one open document in order, joining changes made while a save runs. */
export class DocumentSession {
  readonly #library: DocumentLibrary;
  readonly #onChange: (state: SaveState, document: WritingDocument) => void;
  #document: WritingDocument;
  #pending: Change | null = null;
  #forceVersion = false;
  #running: Promise<boolean> | null = null;

  constructor(
    library: DocumentLibrary,
    document: WritingDocument,
    onChange: (state: SaveState, document: WritingDocument) => void
  ) {
    this.#library = library;
    this.#document = document;
    this.#onChange = onChange;
  }

  get document(): WritingDocument {
    return { ...this.#document, ...this.#pending };
  }

  /** Resolves to whether everything is stored. A failed change is kept and retried. */
  save(change: Change = {}, forceVersion = false): Promise<boolean> {
    if (Object.keys(change).length || forceVersion) {
      this.#pending = { ...this.#pending, ...change };
      this.#forceVersion ||= forceVersion;
    }
    this.#running ??= this.#run().finally(() => {
      this.#running = null;
    });
    return this.#running;
  }

  async #run(): Promise<boolean> {
    while (this.#pending) {
      const change = this.#pending;
      const force = this.#forceVersion;
      this.#pending = null;
      this.#forceVersion = false;
      this.#onChange('saving', { ...this.#document, ...change });
      try {
        this.#document = await this.#library.save(this.#document, change, force);
      } catch {
        this.#pending = { ...change, ...(this.#pending as Change | null) };
        this.#forceVersion ||= force;
        this.#onChange('failed', this.document);
        return false;
      }
    }
    this.#onChange('saved', this.#document);
    return true;
  }
}
