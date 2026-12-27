import { isReferencesLabel } from '@hurriyet/core/article';
import type { LintInput, LintIssue } from '@hurriyet/core/linter';
import type { Node } from '@tiptap/pm/model';

interface LintDocument extends LintInput {
  /** Text range of the block an issue belongs to. */
  locate: (issue: LintIssue) => { from: number; to: number };
}

function toMarkdown(block: Node): string {
  let text = '';
  block.forEach((child) => {
    if (!child.isText) {
      text += ' ';
      return;
    }
    const value = child.text ?? '';
    const italic = child.marks.some((mark) => mark.type.name === 'italic');
    text += italic && value.trim() ? value.replace(/\S(?:.*\S)?/s, '*$&*') : value;
  });
  return text;
}

export function toLintDocument(doc: Node): LintDocument {
  const blocks: { offset: number; from: number; to: number }[] = [];
  const referenceBlocks: { from: number; to: number }[] = [];
  const references: string[] = [];
  let body = '';
  let inReferences = false;

  doc.descendants((node, pos) => {
    if (!node.isTextblock) return true;
    const range = { from: pos + 1, to: pos + 1 + node.content.size };
    const label = node.textContent.trim();

    if (isReferencesLabel(label)) {
      inReferences = true;
    } else if (inReferences && node.type.name !== 'heading') {
      if (label) {
        references.push(toMarkdown(node).trim());
        referenceBlocks.push(range);
      }
    } else {
      inReferences = false;
      if (node.type.name !== 'codeBlock') {
        blocks.push({ offset: body.length, ...range });
        body += `${toMarkdown(node)}\n\n`;
      }
    }
    return false;
  });

  return {
    body,
    references,
    locate: (issue) => {
      const { from, to } =
        issue.part === 'references'
          ? referenceBlocks[issue.position]
          : blocks.findLast((block) => block.offset <= issue.position)!;
      return { from, to };
    },
  };
}
