import { DEFAULT_TITLE } from '@hurriyet/core/document';
import type { NewDocument } from '@hurriyet/core/library';
import { docxExporter, docxImporter } from './docx';
import type { Exporter, Importer } from './format';
import { markdownExporter, markdownImporter } from './markdown';

export const exporters: readonly Exporter[] = [markdownExporter, docxExporter];
export const importers: readonly Importer[] = [markdownImporter, docxImporter];

export async function importFile(file: File): Promise<NewDocument> {
  const name = file.name.toLowerCase();
  const importer = importers.find(({ extensions }) => extensions.some((end) => name.endsWith(end)));
  if (!importer) throw new Error('Unsupported file type');
  return importer.import(file, file.name.replace(/\.[^.]+$/, '') || DEFAULT_TITLE);
}
