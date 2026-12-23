// Frozen schema versions must not change. schema/frozen.json lists the
// SHA-256 of every file of each frozen version; a change to the format needs
// a new schemaVersion, a new schema/vN/ folder and a migration instead.
//
//   node scripts/check-frozen-schemas.mjs          check
//   node scripts/check-frozen-schemas.mjs --freeze vN   record vN's hashes
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const listPath = join(root, 'schema/frozen.json');
const frozen = JSON.parse(readFileSync(listPath, 'utf8'));

const hashes = (version) =>
  Object.fromEntries(
    readdirSync(join(root, 'schema', version))
      .filter((f) => f.endsWith('.json'))
      .sort()
      .map((f) => [f, createHash('sha256').update(readFileSync(join(root, 'schema', version, f))).digest('hex')]),
  );

const freeze = process.argv.indexOf('--freeze');
if (freeze !== -1) {
  const version = process.argv[freeze + 1];
  if (!/^v\d+$/.test(version ?? '')) throw new Error('usage: --freeze vN');
  frozen.versions[version] = hashes(version);
  writeFileSync(listPath, `${JSON.stringify(frozen, null, 2)}\n`);
  console.log(`froze schema/${version}`);
  process.exit(0);
}

if (Object.keys(frozen.versions).length === 0) console.log('no schema version is frozen yet');

let failed = false;
for (const [version, expected] of Object.entries(frozen.versions)) {
  const actual = hashes(version);
  for (const file of new Set([...Object.keys(expected), ...Object.keys(actual)])) {
    if (expected[file] === actual[file]) {
      console.log(`ok   schema/${version}/${file}`);
    } else {
      failed = true;
      console.log(
        `FAIL schema/${version}/${file} ${actual[file] ? (expected[file] ? 'changed' : 'was added') : 'was removed'}`,
      );
    }
  }
}
if (failed) {
  console.log('\nFrozen schema versions must not change. Add the change as a new schemaVersion with a migration.');
  process.exit(1);
}
