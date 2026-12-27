import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import {
  extractDoi,
  lintApa,
  parseReferences,
  titlesMatch,
} from '../packages/core/src/apa.ts';
import type { LintIssue } from '../packages/core/src/linter.ts';
import { parseFrontmatter } from '../packages/core/src/frontmatter.ts';

const CONTENT_DIR = 'content/arastirmalar';

const args = process.argv.slice(2);
const checkDois = args.includes('--doi');
const requested = args.filter((arg) => !arg.startsWith('--'));
const files = requested.length
  ? requested
  : readdirSync(CONTENT_DIR)
      .filter((name) => name.endsWith('.md'))
      .sort()
      .map((name) => join(CONTENT_DIR, name));

function asList(value: string | number | string[] | undefined): string[] {
  return Array.isArray(value) ? value : [];
}

async function getJson(url: string): Promise<{ status: number; data: any }> {
  const response = await fetch(url, { signal: AbortSignal.timeout(15_000) });
  return {
    status: response.status,
    data: response.ok ? await response.json() : null,
  };
}

async function lintDois(references: string[]): Promise<LintIssue[]> {
  const issues: LintIssue[] = [];
  const parsed = parseReferences(references);
  for (const [position, reference] of references.entries()) {
    const doi = extractDoi(reference);
    if (!doi) continue;
    const add = (message: string) =>
      issues.push({
        rule: 'doi-dogrulama',
        severity: 'warning',
        message,
        excerpt: parsed[position].plain,
        part: 'references',
        position,
      });
    try {
      const work = await getJson(`https://api.crossref.org/works/${encodeURIComponent(doi)}`);
      if (work.status === 404) {
        const handle = await getJson(`https://doi.org/api/handles/${encodeURIComponent(doi)}`);
        if (handle.status === 404) add(`DOI bulunamadı: ${doi}`);
        else if (handle.status !== 200) add(`DOI doğrulanamadı (HTTP ${handle.status}): ${doi}`);
        continue;
      }
      if (work.status !== 200) {
        add(`DOI doğrulanamadı (HTTP ${work.status}): ${doi}`);
        continue;
      }
      const titles: string[] = [
        ...(work.data.message.title ?? []),
        ...(work.data.message['original-title'] ?? []),
      ];
      if (titles.length && !titles.some((title) => titlesMatch(title, parsed[position].title))) {
        add(`DOI başka bir esere ait görünüyor: “${titles[0]}”`);
      }
    } catch {
      add(`DOI doğrulanamadı (bağlantı hatası): ${doi}`);
    }
  }
  return issues;
}

function lineOf(raw: string, content: string, references: string[], issue: LintIssue): number {
  const offset =
    issue.part === 'body'
      ? raw.lastIndexOf(content) + issue.position
      : raw.indexOf(references[issue.position].replace(/"/g, '\\"'));
  return offset < 0 ? 1 : raw.slice(0, offset).split('\n').length;
}

function escapeAnnotation(text: string): string {
  return text.replace(/%/g, '%25').replace(/\r/g, '%0D').replace(/\n/g, '%0A');
}

let errors = 0;
let warnings = 0;

for (const file of files) {
  const raw = readFileSync(file, 'utf8').replace(/\r\n/g, '\n');
  const { data, content } = parseFrontmatter(raw);
  const references = asList(data.references);
  const issues = lintApa({ body: content, references, ignore: asList(data.apa_ignore) });
  if (checkDois) issues.push(...(await lintDois(references)));
  if (!issues.length) continue;

  const path = relative(process.cwd(), file);
  console.log(`\n${path}`);
  for (const issue of issues) {
    const line = lineOf(raw, content, references, issue);
    const label = issue.severity === 'error' ? 'hata ' : 'uyarı';
    if (issue.severity === 'error') errors++;
    else warnings++;
    console.log(`  ${line}  ${label}  ${issue.message}  [${issue.rule}]\n      ${issue.excerpt}`);
    if (process.env.GITHUB_ACTIONS) {
      console.log(
        `::${issue.severity} file=${path},line=${line},title=APA 7 (${issue.rule})::${escapeAnnotation(`${issue.message} ${issue.excerpt}`)}`
      );
    }
  }
}

console.log(`\nAPA 7: ${files.length} dosya, ${errors} hata, ${warnings} uyarı`);
process.exitCode = errors ? 1 : 0;
