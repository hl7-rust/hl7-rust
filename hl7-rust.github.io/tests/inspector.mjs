import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { message } from '../src/lib/data/oru.ts';
import { inspect } from '../src/lib/inspector.ts';

const bytes = await readFile(new URL('../src/lib/inspector.wasm', import.meta.url));
const parser = await WebAssembly.compile(bytes);
const header = 'MSH|^~\\&|LAB||||20260814||ADT^A08|1|T|2.5';

test('the quick start has the same names, values and paths in the browser', () => {
  const [version, root] = inspect(parser, message);
  assert.equal(version, '2.5');
  assert.equal(root.name, 'ORU_R01');
  assert.equal(root.children.length, 8);
  const field = root.children.at(-1).children.find(n => n.name === 'OBX.5');
  assert.equal(field.path, 'OBX[2]-5[1]');
  assert.equal(field.text, '55');
  const name = root.children[1].children.find(n => n.name === 'PID.5');
  assert.equal(name.children[0].name, 'XPN.1');
  assert.equal(name.children[0].text, 'EVERYWOMAN');
  assert.deepEqual(inspect(parser, message.replaceAll('\n', '\r\n')), [version, root]);
});

test('omitted values, nulls, escaped characters and Unicode survive the bridge', () => {
  const [, root] = inspect(parser, header + '\rZTX||""~Å雪\\F\\Ω|<test>');
  assert.equal(root.name, 'ADT_A01');
  const fields = root.children[1].children;
  assert.deepEqual(fields.map(n => n.path), ['ZTX[1]-2[1]', 'ZTX[1]-2[2]', 'ZTX[1]-3[1]']);
  assert.equal(fields[0].null, true);
  assert.equal(fields[1].text, 'Å雪|Ω');
  assert.equal(fields[2].text, '<test>');
});

test('each invocation starts empty and reports bad input without its text', () => {
  const privateText = 'SYNTHETIC-MARKER';
  for (const text of [privateText, header.replace('2.5', privateText), header + '\r' + header, header + '\rBTS|1']) {
    const result = inspect(parser, text);
    assert.equal(typeof result, 'string');
    assert.ok(!result.includes(privateText));
  }
  const [, root] = inspect(parser, header);
  assert.equal(root.children.length, 1);
  assert.equal(root.children[0].path, 'MSH[1]');
});

test('limits apply to bytes, segment names and the decoded tree', () => {
  const prefix = header + '\nZTX|';
  const exact = prefix.padEnd(16 * 1024, 'x');
  assert.equal(inspect(parser, exact)[1].children[1].children[0].text.length, exact.length - prefix.length);
  assert.match(inspect(parser, exact.slice(0, -1) + 'é'), /16 KiB/);
  assert.match(inspect(parser, header + '\n' + 'Z'.repeat(17) + '|1'), /16 bytes/);
  assert.match(inspect(parser, header + '\nZTX|1'.repeat(520)), /1,024/);
});

test('the shipped parser recognizes quote delimiters at each level', () => {
  for (const encoding of ['^~"&', '^~\\&"']) {
    const [, root] = inspect(parser, 'MSH|' + encoding + '|LAB||||1||ACK|1|T|2.7\rZTX|""|A^""|A&""');
    const [field, composite, nested] = root.children[1].children;
    for (const node of [field, composite.children[1], nested.children[0].children[1]]) {
      assert.equal(node.null, false);
      assert.equal(node.text, '""');
    }
  }
});
