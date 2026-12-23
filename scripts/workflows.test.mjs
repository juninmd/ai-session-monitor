import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const workflowsDir = fileURLToPath(new URL('../.github/workflows/', import.meta.url));
const files = readdirSync(workflowsDir)
  .filter((name) => /\.ya?ml$/.test(name))
  .sort();

function usesEntries(name) {
  const source = readFileSync(join(workflowsDir, name), 'utf8');
  return source.split(/\r?\n/).flatMap((line, index) => {
    const match = /^\s*(?:-\s*)?uses:\s*(\S+)/.exec(line);
    if (!match) return [];
    return [{ line: index + 1, value: match[1].replace(/^['"]|['"]$/g, '') }];
  });
}

test('workflows exist and every remote action is pinned or a base-actions reusable', () => {
  assert.ok(files.length > 0, 'no workflow files found');
  for (const name of files) {
    for (const { line, value } of usesEntries(name)) {
      if (value.startsWith('./')) continue;
      if (value.startsWith('juninmd/base-actions/')) {
        assert.match(value, /@main$/, `${name}:${line} base-actions workflow must use @main`);
        continue;
      }
      assert.match(
        value,
        /@[0-9a-f]{40}$/,
        `${name}:${line} action ${value} must be pinned to a full commit SHA`,
      );
    }
  }
});
