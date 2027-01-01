// A .zip that says it has the files of an arcade set of catalog.json, and is empty: enough for the launcher to show its game, and not to play it.
// Usage: node scripts/made-up-set.mjs sf2.zip where/to/write.zip

import { readFileSync, writeFileSync } from 'node:fs';

const [, , name, path] = process.argv;
const catalog = JSON.parse(readFileSync(new URL('../catalog.json', import.meta.url), 'utf8'));
const files = catalog.flatMap((game) => game.versions).flatMap((version) => version.files);
const set = files.find((one) => one.file === name)?.sets?.at(-1);
if (!set || !path) throw new Error('made-up-set.mjs: the name of a set and a path are needed');

const local = [];
const directory = [];
let offset = 0;
for (const [index, crc] of set.entries()) {
  const file = Buffer.from(`file${index}`);
  const about = Buffer.alloc(26);
  about.writeUInt16LE(20, 0);
  about.writeUInt16LE(0x21, 8);
  about.writeUInt32LE(parseInt(crc, 16), 10);
  about.writeUInt16LE(file.length, 22);
  const entry = Buffer.concat([Buffer.from('PK\x03\x04'), about, file]);
  const rest = Buffer.alloc(14);
  rest.writeUInt32LE(offset, 10);
  directory.push(Buffer.from('PK\x01\x02'), Buffer.from([20, 0]), about, rest, file);
  local.push(entry);
  offset += entry.length;
}
const list = Buffer.concat(directory);
const end = Buffer.alloc(22);
end.write('PK\x05\x06', 'latin1');
end.writeUInt16LE(set.length, 8);
end.writeUInt16LE(set.length, 10);
end.writeUInt32LE(list.length, 12);
end.writeUInt32LE(offset, 16);
writeFileSync(path, Buffer.concat([...local, list, end]));
