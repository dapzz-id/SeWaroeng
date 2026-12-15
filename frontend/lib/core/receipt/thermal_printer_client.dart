import 'thermal_printer_stub.dart'
    if (dart.library.io) 'thermal_printer_io.dart' as impl;

class ThermalPrintResult {
  final bool success;
  final String message;

  const ThermalPrintResult({required this.success, required this.message});
}

class ThermalPrinterClient {
  ThermalPrinterClient._();

  static Future<ThermalPrintResult> sendEscPosToLanPrinter({
    required String host,
    int port = 9100,
    required List<int> bytes,
  }) {
    return impl.sendEscPosToLanPrinter(host: host, port: port, bytes: bytes);
  }
}
