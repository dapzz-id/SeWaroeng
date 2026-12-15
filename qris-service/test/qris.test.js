import test from 'node:test';
import assert from 'node:assert/strict';
import QRCode from 'qrcode';
import { calculateCRC16, convertStaticToDynamic, parseQrisMetadata } from '../src/qris.js';

function tlv(tag, value) {
  return `${tag}${String(value.length).padStart(2, '0')}${value}`;
}

function buildSampleStaticQris() {
  const mai = tlv('00', 'ID.CO.BRI.WWW') + tlv('01', '936000020123456789') + tlv('02', '000000000123456');
  const rawWithoutCrc =
    tlv('00', '01') +
    tlv('01', '11') +
    tlv('26', mai) +
    tlv('52', '5499') +
    tlv('53', '360') +
    tlv('58', 'ID') +
    tlv('59', 'SEWAROENG CENTER') +
    tlv('60', 'JAKARTA') +
    tlv('61', '12110') +
    '6304';
  return rawWithoutCrc + calculateCRC16(rawWithoutCrc);
}

test('parseQrisMetadata validates EMVCo static QRIS & merchant metadata', () => {
  const sample = buildSampleStaticQris();
  const meta = parseQrisMetadata(sample);
  assert.equal(meta.valid, true);
  assert.equal(meta.is_static, true);
  assert.equal(meta.merchant_name, 'SEWAROENG CENTER');
  assert.equal(meta.merchant_city, 'JAKARTA');
});

test('convertStaticToDynamic flips 01->12, injects tag 54 amount, and recomputes valid CRC16', () => {
  const sample = buildSampleStaticQris();
  const res = convertStaticToDynamic(sample, 149123);

  assert.equal(res.amount, 149123);
  assert.match(res.dynamic_qris, /^000201010212/);
  assert.ok(res.dynamic_qris.includes('54061491235802ID'));

  const reparsed = parseQrisMetadata(res.dynamic_qris);
  assert.equal(reparsed.valid, true);
  assert.equal(reparsed.is_static, false);
  assert.equal(reparsed.amount, '149123');
});

test('parseQrisMetadata rejects tampered checksum', () => {
  const sample = buildSampleStaticQris();
  const tampered = sample.slice(0, -1) + (sample.endsWith('0') ? '1' : '0');
  const meta = parseQrisMetadata(tampered);
  assert.equal(meta.valid, false);
});

test('QRCode.toDataURL renders PNG payload for pickup QR codes', async () => {
  const dataUrl = await QRCode.toDataURL('SWG-PICKUP:PKP-1234ABCD', {
    width: 320,
    margin: 2,
    errorCorrectionLevel: 'M',
  });
  assert.ok(dataUrl.startsWith('data:image/png;base64,'));
  assert.ok(dataUrl.length > 100);
});
