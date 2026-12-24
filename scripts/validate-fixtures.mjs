// Validates every fixture score against the JSON Schema for its schemaVersion.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';

const root = fileURLToPath(new URL('..', import.meta.url));
const ajv = new Ajv2020({ allErrors: true, strict: true });
const validators = new Map();

function validatorFor(version) {
  if (!validators.has(version)) {
    const path = join(root, 'schema', `v${version}`, 'score.schema.json');
    validators.set(version, ajv.compile(JSON.parse(readFileSync(path, 'utf8'))));
  }
  return validators.get(version);
}

let failures = 0;
const files = readdirSync(join(root, 'fixtures')).filter((f) => f.endsWith('.notare.json'));
for (const file of files) {
  const score = JSON.parse(readFileSync(join(root, 'fixtures', file), 'utf8'));
  const validate = validatorFor(score.schemaVersion);
  if (validate(score)) {
    console.log(`ok   ${file}`);
  } else {
    failures++;
    console.log(`FAIL ${file}`);
    for (const error of validate.errors) console.log(`     ${error.instancePath} ${error.message}`);
  }
}
if (files.length === 0) {
  console.error('no fixtures found');
  process.exit(1);
}
process.exit(failures ? 1 : 0);
