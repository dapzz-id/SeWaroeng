import 'dart:convert';
import '../receipt/receipt_models.dart';

/// Builds 58mm/80mm plain-text thermal previews, ESC/POS raw byte payloads,
/// and Kitchen/Bar Checker tickets without external native printer dependencies.
class ThermalReceiptBuilder {
  ThermalReceiptBuilder._();

  static String formatRupiah(int amount) {
    final isNeg = amount < 0;
    final str = amount.abs().toString();
    final buf = StringBuffer();
    for (int i = 0; i < str.length; i++) {
      if (i > 0 && (str.length - i) % 3 == 0) buf.write('.');
      buf.write(str[i]);
    }
    return '${isNeg ? '-' : ''}Rp ${buf.toString()}';
  }

  static String _padRow(String left, String right, int width) {
    final safeLeft = left.trim();
    final safeRight = right.trim();
    final minGap = 1;
    if (safeLeft.length + safeRight.length + minGap <= width) {
      final spaces = width - safeLeft.length - safeRight.length;
      return '$safeLeft${' ' * spaces}$safeRight';
    }
    final maxLeft = (width - safeRight.length - minGap).clamp(4, width);
    final clipped = safeLeft.length > maxLeft
        ? '${safeLeft.substring(0, maxLeft - 1)}…'
        : safeLeft;
    final spaces = (width - clipped.length - safeRight.length).clamp(1, width);
    return '$clipped${' ' * spaces}$safeRight';
  }

  static String _center(String text, int width) {
    final trimmed = text.trim();
    if (trimmed.length >= width) return trimmed;
    final leftPad = ((width - trimmed.length) / 2).floor();
    return '${' ' * leftPad}$trimmed';
  }

  /// Generates clean fixed-width thermal receipt text (32 cols for 58mm, 48 cols for 80mm).
  static String buildReceiptText(
    ReceiptModel r, {
    int paperWidthMm = 58,
    String? customFooter,
  }) {
    final cols = paperWidthMm >= 80 ? 48 : 32;
    final line = '-' * cols;
    final doubleLine = '=' * cols;
    final sb = StringBuffer();

    if (r.isReprint) {
      sb.writeln(_center('** SALINAN STRUK #${r.reprintCount} **', cols));
    }
    sb.writeln(_center(r.businessName.toUpperCase(), cols));
    sb.writeln(_center(r.outletName, cols));
    if (r.outletAddress != null && r.outletAddress!.isNotEmpty) {
      sb.writeln(_center(r.outletAddress!, cols));
    }
    if (r.outletPhone != null && r.outletPhone!.isNotEmpty) {
      sb.writeln(_center('Telp: ${r.outletPhone!}', cols));
    }
    sb.writeln(doubleLine);

    sb.writeln(_padRow('No. Struk', r.receiptNumber, cols));
    sb.writeln(_padRow('Ref', r.saleReferenceNumber, cols));
    sb.writeln(_padRow('Kasir', r.cashierName, cols));
    if (r.customerName != null) {
      sb.writeln(_padRow('Pelanggan', r.customerName!, cols));
    }
    if (r.issuedAt != null) {
      final d = r.issuedAt!.toLocal();
      final dt =
          '${d.day.toString().padLeft(2, '0')}/${d.month.toString().padLeft(2, '0')}/${d.year} '
          '${d.hour.toString().padLeft(2, '0')}:${d.minute.toString().padLeft(2, '0')}';
      sb.writeln(_padRow('Waktu', dt, cols));
    }
    sb.writeln(line);

    for (final item in r.items) {
      final qtyStr = item.quantity % 1 == 0
          ? item.quantity.toInt().toString()
          : item.quantity.toString();
      final name = item.variantName != null && item.variantName!.isNotEmpty
          ? '${item.name} (${item.variantName})'
          : item.name;
      sb.writeln(name);
      sb.writeln(
        _padRow(
          '  $qtyStr x ${formatRupiah(item.unitPriceMinor)}',
          formatRupiah(item.subtotalMinor),
          cols,
        ),
      );
      if (item.discountMinor > 0) {
        sb.writeln(
          _padRow('  Diskon Item', '-${formatRupiah(item.discountMinor)}', cols),
        );
      }
    }

    sb.writeln(line);
    sb.writeln(_padRow('Subtotal', formatRupiah(r.subtotalMinor), cols));
    if (r.discountMinor > 0) {
      sb.writeln(_padRow('Diskon', '-${formatRupiah(r.discountMinor)}', cols));
    }
    if (r.taxMinor > 0) {
      sb.writeln(_padRow('Pajak / Service', formatRupiah(r.taxMinor), cols));
    }
    sb.writeln(doubleLine);
    sb.writeln(_padRow('TOTAL', formatRupiah(r.totalMinor), cols));
    sb.writeln(line);

    for (final p in r.payments) {
      sb.writeln(_padRow('Bayar (${p.method.toUpperCase()})', formatRupiah(p.amountMinor), cols));
      if (p.changeMinor > 0) {
        sb.writeln(_padRow('Kembalian', formatRupiah(p.changeMinor), cols));
      }
    }

    sb.writeln(doubleLine);
    sb.writeln(_center(customFooter ?? 'Terima kasih atas kunjungan Anda!', cols));
    sb.writeln(_center('Powered by SeWaroeng POS', cols));
    sb.writeln('');
    return sb.toString();
  }

  /// Generates ESC/POS binary command payload (ESC @ initialize, content, feed & cut).
  static List<int> buildEscPosBytes(
    ReceiptModel r, {
    int paperWidthMm = 58,
    String? customFooter,
  }) {
    final text = buildReceiptText(
      r,
      paperWidthMm: paperWidthMm,
      customFooter: customFooter,
    );
    return <int>[
      0x1B, 0x40, // ESC @ - Initialize printer
      0x1B, 0x61, 0x00, // ESC a 0 - Left align
      ...utf8.encode(text),
      0x0A, 0x0A, 0x0A, // Feed lines before cut
      0x1D, 0x56, 0x41, 0x03, // GS V A 3 - Partial cut
    ];
  }
}
