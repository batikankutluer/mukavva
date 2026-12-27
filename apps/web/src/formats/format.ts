import type { Meta } from '@hurriyet/core/document';
import type { NewDocument } from '@hurriyet/core/library';
import type { JSONContent } from '@tiptap/core';

export interface ExportInput {
  title: string;
  content: JSONContent;
  meta: Meta;
}

export interface ExportedFile {
  fileName: string;
  blob: Blob;
  /** Shown to the user after the download. */
  note?: string;
}

/** Register implementations in `index.ts`; the File menu lists them. */
export interface Exporter {
  id: string;
  label: string;
  export(input: ExportInput): Promise<ExportedFile>;
}

export interface Importer {
  /** File name endings, with the dot. */
  extensions: string[];
  import(file: File, title: string): Promise<NewDocument>;
}
