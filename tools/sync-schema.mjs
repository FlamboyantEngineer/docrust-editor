#!/usr/bin/env node
// Regenerates crates/model/contract/stored-schema.json from a document-editor checkout:
//   node tools/sync-schema.mjs <path to document-editor>
// The checkout needs its dependencies installed (`npm ci`). The dump runs as a Vitest test there,
// so it reads the schema exactly as the editor builds it, and is removed afterwards.
import { copyFileSync, rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const editor = resolve(process.argv[2] ?? join(here, '..', '..', 'document-editor'));
const dump = join(editor, 'src', 'stored-schema.dump.test.ts');
const out = resolve(here, '..', 'crates', 'model', 'contract', 'stored-schema.json');

copyFileSync(join(here, 'stored-schema.dump.test.ts'), dump);
try {
  execFileSync('npx', ['vitest', 'run', 'src/stored-schema.dump.test.ts'], {
    cwd: editor,
    env: { ...process.env, STORED_SCHEMA_OUT: out },
    stdio: 'inherit',
  });
} finally {
  rmSync(dump, { force: true });
}
console.log(`wrote ${out}`);
