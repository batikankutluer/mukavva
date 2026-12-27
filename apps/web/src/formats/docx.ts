import { slugifyHeading } from '@hurriyet/core/frontmatter';
import type { Exporter, Importer } from './format';

export const docxExporter: Exporter = {
  id: 'docx',
  label: 'Word indir (.docx)',
  async export({ title, content }) {
    const { exportDocx } = await import('./exportDocx');
    return {
      fileName: `${slugifyHeading(title) || 'taslak'}.docx`,
      blob: await exportDocx(content, title),
    };
  },
};

export const docxImporter: Importer = {
  extensions: ['.docx'],
  async import(file, title) {
    const { default: mammoth } = await import('mammoth');
    const { value } = await mammoth.convertToHtml({ arrayBuffer: await file.arrayBuffer() });
    return { title, content: { html: value } };
  },
};
