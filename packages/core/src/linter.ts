export type Severity = 'error' | 'warning';

export interface LintIssue {
  rule: string;
  severity: Severity;
  message: string;
  excerpt: string;
  part: 'body' | 'references';
  /** Character offset in the body, or index in the reference list. */
  position: number;
}

export interface LintInput {
  /** Markdown body, without the reference list. */
  body: string;
  /** Reference entries; italics are written as *text*. */
  references: string[];
  /** Exact excerpts the linter should skip. */
  ignore?: string[];
}

/** An optional check of the text. Register it in `linters.ts` to offer it in both apps. */
export interface Linter {
  id: string;
  name: string;
  /** Shown with the results. */
  hint?: string;
  lint(input: LintInput): LintIssue[];
}
