/**
 * EMVCo / QRIS Static-to-Dynamic converter aligned with verssache/QRIS-Dinamis.
 * Polynomial: 0x1021, Init: 0xFFFF (CRC16-CCITT).
 */

export function calculateCRC16(payload) {
  let crc = 0xffff;
  for (let i = 0; i < payload.length; i++) {
    let x = ((crc >> 8) ^ payload.charCodeAt(i)) & 0xff;
    x ^= x >> 4;
    crc = ((crc << 8) ^ (x << 12) ^ (x << 5) ^ x) & 0xffff;
  }
  return crc.toString(16).toUpperCase().padStart(4, '0');
}

function parseTopLevelTlv(qris) {
  const tags = [];
  let idx = 0;
  while (idx + 4 <= qris.length) {
    const tag = qris.slice(idx, idx + 2);
    const lenStr = qris.slice(idx + 2, idx + 4);
    if (!/^\d{2}$/.test(tag) || !/^\d{2}$/.test(lenStr)) {
      throw new Error(`Invalid EMVCo TLV header near index ${idx}`);
    }
    const len = Number.parseInt(lenStr, 10);
    const valStart = idx + 4;
    const valEnd = valStart + len;
    if (valEnd > qris.length) {
      throw new Error(`Truncated TLV value for tag ${tag}`);
    }
    const value = qris.slice(valStart, valEnd);
    tags.push({ tag, value });
    idx = valEnd;
  }
  if (idx !== qris.length) {
    throw new Error('Trailing malformed bytes in QRIS payload');
  }
  return tags;
}

function formatTlv(tag, value) {
  const strVal = String(value);
  const len = strVal.length.toString().padStart(2, '0');
  return `${tag}${len}${strVal}`;
}

export function parseQrisMetadata(rawQris) {
  const qris = String(rawQris || '').trim();
  if (qris.length < 24 || !qris.startsWith('0002')) {
    return { valid: false, error: 'Payload bukan format EMVCo QRIS yang valid.' };
  }

  let tags;
  try {
    tags = parseTopLevelTlv(qris);
  } catch (err) {
    return { valid: false, error: err.message };
  }

  const crcTag = tags.find((t) => t.tag === '63');
  if (!crcTag || crcTag.value.length !== 4) {
    return { valid: false, error: 'Tag CRC16 (63) tidak ditemukan atau tidak valid.' };
  }

  const bodyWithoutCrc = qris.slice(0, qris.length - 4);
  const expectedCrc = calculateCRC16(bodyWithoutCrc);
  if (expectedCrc !== crcTag.value.toUpperCase()) {
    return {
      valid: false,
      error: `Checksum CRC16 tidak cocok (diterima ${crcTag.value}, seharusnya ${expectedCrc}).`,
    };
  }

  const initTag = tags.find((t) => t.tag === '01')?.value || '11';
  const merchantName = tags.find((t) => t.tag === '59')?.value || 'Merchant';
  const merchantCity = tags.find((t) => t.tag === '60')?.value || '';
  const amount = tags.find((t) => t.tag === '54')?.value || null;

  return {
    valid: true,
    is_static: initTag === '11',
    initiation_method: initTag,
    merchant_name: merchantName,
    merchant_city: merchantCity,
    amount,
    crc16: crcTag.value.toUpperCase(),
  };
}

export function convertStaticToDynamic(rawStaticQris, amountMinor, options = {}) {
  const qris = String(rawStaticQris || '').trim();
  const meta = parseQrisMetadata(qris);
  if (!meta.valid) {
    throw new Error(meta.error || 'Invalid static QRIS payload');
  }

  const numericAmount = Math.round(Number(amountMinor));
  if (!Number.isFinite(numericAmount) || numericAmount <= 0) {
    throw new Error('Nominal transaksi harus lebih besar dari 0.');
  }

  const tags = parseTopLevelTlv(qris).filter(
    (t) => t.tag !== '63' && t.tag !== '54' && t.tag !== '55' && t.tag !== '56' && t.tag !== '57'
  );

  const rebuilt = [];
  let insertedAmount = false;

  for (const item of tags) {
    if (item.tag === '01') {
      rebuilt.push(formatTlv('01', '12')); // Dynamic QRIS
      continue;
    }

    if (item.tag === '58' && !insertedAmount) {
      rebuilt.push(formatTlv('54', String(numericAmount)));
      if (options.fee_type === 'rupiah' && Number(options.fee_value) > 0) {
        rebuilt.push(formatTlv('55', '02'));
        rebuilt.push(formatTlv('56', String(Math.round(Number(options.fee_value)))));
      } else if (options.fee_type === 'persen' && Number(options.fee_value) > 0) {
        rebuilt.push(formatTlv('55', '03'));
        rebuilt.push(formatTlv('57', String(options.fee_value)));
      }
      insertedAmount = true;
    }

    rebuilt.push(formatTlv(item.tag, item.value));
  }

  if (!insertedAmount) {
    rebuilt.push(formatTlv('54', String(numericAmount)));
  }

  const payloadWithoutCrc = `${rebuilt.join('')}6304`;
  const crc16 = calculateCRC16(payloadWithoutCrc);
  const dynamicQris = `${payloadWithoutCrc}${crc16}`;

  return {
    dynamic_qris: dynamicQris,
    crc16,
    amount: numericAmount,
    merchant_name: meta.merchant_name,
    merchant_city: meta.merchant_city,
  };
}
