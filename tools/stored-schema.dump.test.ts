// Copied into a document-editor checkout by tools/sync-schema.mjs and run there with Vitest: it
// writes the stored schema contract docrust-model builds its canvist schema from.
import { writeFileSync } from 'node:fs';
import { test } from 'vitest';
import { createDocumentSchema } from '../src/model/schema/document-schema.js';
import { DOCUMENT_MARK_ORDER, DOCUMENT_NODE_ORDER } from '../src/model/schema/node-order.js';
import {
  STORED_MARK_TYPES,
  STORED_NODE_TYPES,
  storedAttrName,
} from '../src/model/format/document-format.js';

// The editor's own structure, which the format never stores by name: pages and their parts, the
// holders of captioned tables and code, and the placeholders of kept nodes (DOCE-FORMAT-1.3, 1.5).
// Every other type without a stored name is stored under its schema name.
const NOT_STORED = new Set([
  'doc',
  'page_section',
  'page',
  'page_content',
  'page_footnotes',
  'footnote_entry',
  'page_header',
  'page_footer',
  'table_figure',
  'code_figure',
  'kept_block',
  'kept_inline',
]);

function plain(value: unknown): unknown {
  return value === undefined ? null : JSON.parse(JSON.stringify(value));
}

test('dump the stored schema contract', () => {
  const schema = createDocumentSchema();
  const nodes = Object.values(schema.nodes)
    .filter((type) => type.name in DOCUMENT_NODE_ORDER)
    .map((type) => {
      const mapping = STORED_NODE_TYPES[type.name];
      const attrs = Object.entries(type.spec.attrs ?? {}).map(([name, spec]) => ({
        name,
        stored: storedAttrName(mapping, name, type.spec),
        hasDefault: Object.hasOwn(spec, 'default'),
        default: plain(spec.default),
      }));
      // Math holds its source as text in the editor and stores it as its `source` attribute
      // (DOCE-FORMAT-1.1), after the element attributes.
      if (type.name === 'math_inline' || type.name === 'math_display') {
        attrs.push({ name: 'source', stored: 'source', hasDefault: true, default: null });
      }
      return {
        name: type.name,
        stored: mapping?.type ?? (NOT_STORED.has(type.name) ? null : type.name),
        inline: type.isInline,
        leaf: type.isLeaf,
        content: type.spec.content ?? '',
        group: type.spec.group ?? '',
        marks: type.spec.marks ?? null,
        attrs,
      };
    });
  const marks = Object.values(schema.marks)
    .filter((type) => type.name in DOCUMENT_MARK_ORDER)
    .map((type) => {
      const mapping = STORED_MARK_TYPES[type.name];
      // Math holds its source as text in the editor and stores it as its `source` attribute
      // (DOCE-FORMAT-1.1), after the element attributes.
      if (type.name === 'math_inline' || type.name === 'math_display') {
        attrs.push({ name: 'source', stored: 'source', hasDefault: true, default: null });
      }
      return {
        name: type.name,
        stored: mapping?.type ?? type.name,
        overlapping: !type.excludes(type),
        excludes: Object.values(schema.marks)
          .filter((other) => other !== type && type.excludes(other))
          .map((other) => other.name),
        inclusive: type.spec.inclusive ?? true,
        attrs: Object.entries(type.spec.attrs ?? {}).map(([name, spec]) => ({
          name,
          stored: storedAttrName(mapping, name, type.spec),
          hasDefault: Object.hasOwn(spec, 'default'),
          default: plain(spec.default),
        })),
      };
    });
  const out = process.env.STORED_SCHEMA_OUT ?? 'stored-schema.json';
  writeFileSync(out, `${JSON.stringify({ nodes, marks }, null, 2)}\n`);
});
