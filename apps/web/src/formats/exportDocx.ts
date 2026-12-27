import type { JSONContent } from '@tiptap/core';
import {
  AlignmentType,
  BorderStyle,
  Document,
  ExternalHyperlink,
  Header,
  HeadingLevel,
  ImageRun,
  LevelFormat,
  LineRuleType,
  Packer,
  PageNumber,
  Paragraph,
  Table,
  TableCell,
  TableRow,
  TextRun,
  WidthType,
  type IParagraphOptions,
  type ParagraphChild,
} from 'docx';
import { INDENT_PT } from '../editor/extensions';

const TWIPS = 20;
const INDENT = INDENT_PT * TWIPS;
const PAGE_WIDTH_PX = 600;
const MAX_LIST_LEVEL = 8;

const HEADINGS = [
  HeadingLevel.HEADING_1,
  HeadingLevel.HEADING_2,
  HeadingLevel.HEADING_3,
  HeadingLevel.HEADING_4,
  HeadingLevel.HEADING_5,
];
const HEADING_SIZES = [20, 16, 13, 12, 12];
const ALIGNMENTS = {
  left: AlignmentType.LEFT,
  center: AlignmentType.CENTER,
  right: AlignmentType.RIGHT,
  justify: AlignmentType.JUSTIFIED,
};

interface Context {
  bold?: boolean;
  quoteDepth: number;
}

function toHex(color: unknown): string | undefined {
  if (typeof color !== 'string') return undefined;
  const hex = /^#([0-9a-f]{6})/i.exec(color)?.[1];
  if (hex) return hex;
  const short = /^#([0-9a-f]{3})$/i.exec(color)?.[1];
  if (short) return [...short].map((digit) => digit + digit).join('');
  const rgb = /^rgba?\((\d+),\s*(\d+),\s*(\d+)/.exec(color);
  return rgb
    ?.slice(1)
    .map((part) => Number(part).toString(16).padStart(2, '0'))
    .join('');
}

function toHalfPoints(size: unknown): number | undefined {
  const match = /^([\d.]+)(pt|px)$/.exec(String(size ?? ''));
  return match ? Math.round(Number(match[1]) * (match[2] === 'px' ? 0.75 : 1) * 2) : undefined;
}

function inline(nodes: JSONContent[] = [], bold = false): ParagraphChild[] {
  return nodes.map((node) => {
    if (node.type === 'hardBreak') return new TextRun({ break: 1 });
    const mark = (type: string) => node.marks?.find((item) => item.type === type);
    const style = mark('textStyle')?.attrs;
    const link = mark('link')?.attrs?.href;
    const highlight = mark('highlight');
    const background = highlight ? (toHex(highlight.attrs?.color) ?? 'FFFF00') : undefined;
    const run = new TextRun({
      text: node.text ?? '',
      bold: bold || !!mark('bold'),
      italics: !!mark('italic'),
      strike: !!mark('strike'),
      underline: mark('underline') || link ? {} : undefined,
      subScript: !!mark('subscript'),
      superScript: !!mark('superscript'),
      color: toHex(style?.color) ?? (link ? '0563C1' : undefined),
      size: toHalfPoints(style?.fontSize),
      font: mark('code') ? 'Courier New' : style?.fontFamily?.split(',')[0].replace(/['"]/g, ''),
      shading: background ? { fill: background } : undefined,
    });
    return link ? new ExternalHyperlink({ link, children: [run] }) : run;
  });
}

function textBlock(node: JSONContent, context: Context, extra: IParagraphOptions = {}): Paragraph {
  const { textAlign, indent = 0, indentStyle, lineHeight } = node.attrs ?? {};
  const left = (indent + context.quoteDepth) * INDENT;
  return new Paragraph({
    alignment: ALIGNMENTS[textAlign as keyof typeof ALIGNMENTS],
    indent:
      extra.numbering || (!left && !indentStyle)
        ? undefined
        : {
            left: left + (indentStyle === 'hanging' ? INDENT : 0),
            ...(indentStyle === 'hanging' && { hanging: INDENT }),
            ...(indentStyle === 'first' && { firstLine: INDENT }),
          },
    spacing: lineHeight
      ? { line: Math.round(Number(lineHeight) * 240), lineRule: LineRuleType.AUTO }
      : undefined,
    children: inline(node.content, context.bold),
    ...extra,
  });
}

async function imageBlock(node: JSONContent): Promise<Paragraph> {
  const { src, alt, width } = node.attrs ?? {};
  try {
    const element = new Image();
    element.crossOrigin = 'anonymous';
    element.src = src;
    await element.decode();
    const canvas = document.createElement('canvas');
    canvas.width = element.naturalWidth;
    canvas.height = element.naturalHeight;
    canvas.getContext('2d')!.drawImage(element, 0, 0);
    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'));
    const shown = Math.min(Number(width) || element.naturalWidth, PAGE_WIDTH_PX);
    return new Paragraph({
      children: [
        new ImageRun({
          type: 'png',
          data: await blob!.arrayBuffer(),
          transformation: {
            width: shown,
            height: Math.round((shown * element.naturalHeight) / element.naturalWidth),
          },
          altText: { name: alt || 'Görsel', description: alt || '', title: alt || '' },
        }),
      ],
    });
  } catch {
    return new Paragraph({ children: [new TextRun(`[Görsel: ${alt || src}]`)] });
  }
}

export async function exportDocx(doc: JSONContent, title: string): Promise<Blob> {
  let listCount = 0;

  const blocks = async (nodes: JSONContent[] = [], context: Context): Promise<(Paragraph | Table)[]> => {
    const result: (Paragraph | Table)[] = [];
    for (const node of nodes) result.push(...(await block(node, context)));
    return result;
  };

  const list = async (node: JSONContent, context: Context, level: number): Promise<(Paragraph | Table)[]> => {
    const instance = node.type === 'orderedList' ? ++listCount : 0;
    const result: (Paragraph | Table)[] = [];
    for (const item of node.content ?? []) {
      let first = true;
      for (const child of item.content ?? []) {
        if (/List$/.test(child.type ?? '')) {
          result.push(...(await list(child, context, Math.min(level + 1, MAX_LIST_LEVEL))));
        } else if (first && child.type === 'paragraph') {
          if (node.type === 'taskList') {
            result.push(
              new Paragraph({
                indent: { left: INDENT * (level + 1), hanging: INDENT / 2 },
                children: [new TextRun(item.attrs?.checked ? '☒ ' : '☐ '), ...inline(child.content)],
              })
            );
          } else {
            result.push(
              textBlock(child, context, {
                numbering: {
                  reference: node.type === 'orderedList' ? 'numbers' : 'bullets',
                  level,
                  instance,
                },
              })
            );
          }
        } else {
          result.push(...(await block(child, { ...context, quoteDepth: level + 1 })));
        }
        first = false;
      }
    }
    return result;
  };

  const block = async (node: JSONContent, context: Context): Promise<(Paragraph | Table)[]> => {
    switch (node.type) {
      case 'heading':
        return [textBlock(node, context, { heading: HEADINGS[(node.attrs?.level ?? 1) - 1] })];
      case 'bulletList':
      case 'orderedList':
      case 'taskList':
        return list(node, context, 0);
      case 'blockquote':
        return blocks(node.content, { ...context, quoteDepth: context.quoteDepth + 1 });
      case 'codeBlock':
        return (node.content?.[0]?.text ?? '')
          .split('\n')
          .map((line) => new Paragraph({ children: [new TextRun({ text: line, font: 'Courier New', size: 20 })] }));
      case 'horizontalRule':
        return [
          new Paragraph({
            border: { bottom: { style: BorderStyle.SINGLE, size: 6, color: '999999', space: 1 } },
          }),
        ];
      case 'pageBreak':
        return [new Paragraph({ pageBreakBefore: true })];
      case 'image':
        return [await imageBlock(node)];
      case 'table': {
        const rows: TableRow[] = [];
        for (const row of node.content ?? []) {
          const cells: TableCell[] = [];
          for (const cell of row.content ?? []) {
            cells.push(
              new TableCell({
                columnSpan: cell.attrs?.colspan ?? 1,
                rowSpan: cell.attrs?.rowspan ?? 1,
                margins: { top: 60, bottom: 60, left: 100, right: 100 },
                children: await blocks(cell.content, { ...context, bold: cell.type === 'tableHeader' }),
              })
            );
          }
          rows.push(new TableRow({ children: cells }));
        }
        return [new Table({ rows, width: { size: 100, type: WidthType.PERCENTAGE } }), new Paragraph({})];
      }
      default:
        return [textBlock(node, context)];
    }
  };

  const levels = (format: (level: number) => { format: 'decimal' | 'bullet'; text: string }) =>
    Array.from({ length: MAX_LIST_LEVEL + 1 }, (_, level) => ({
      level,
      ...format(level),
      alignment: AlignmentType.LEFT,
      style: { paragraph: { indent: { left: INDENT * (level + 1), hanging: INDENT / 2 } } },
    }));

  const heading = (size: number) => ({
    run: { font: 'Times New Roman', size: size * 2, bold: true, color: '000000' },
    paragraph: { spacing: { before: 240, after: 120 } },
  });

  const file = new Document({
    title,
    styles: {
      default: {
        document: {
          run: { font: 'Times New Roman', size: 24 },
          paragraph: { spacing: { after: 120, line: 384 } },
        },
        heading1: heading(HEADING_SIZES[0]),
        heading2: heading(HEADING_SIZES[1]),
        heading3: heading(HEADING_SIZES[2]),
        heading4: heading(HEADING_SIZES[3]),
        heading5: heading(HEADING_SIZES[4]),
      },
    },
    numbering: {
      config: [
        { reference: 'numbers', levels: levels((level) => ({ format: LevelFormat.DECIMAL, text: `%${level + 1}.` })) },
        { reference: 'bullets', levels: levels(() => ({ format: LevelFormat.BULLET, text: '•' })) },
      ],
    },
    sections: [
      {
        properties: {
          page: {
            size: { width: 11906, height: 16838 },
            margin: { top: 1440, bottom: 1440, left: 1440, right: 1440 },
          },
        },
        headers: {
          default: new Header({
            children: [
              new Paragraph({
                alignment: AlignmentType.RIGHT,
                children: [new TextRun({ children: [PageNumber.CURRENT] })],
              }),
            ],
          }),
        },
        children: await blocks(doc.content, { quoteDepth: 0 }),
      },
    ],
  });
  return Packer.toBlob(file);
}
