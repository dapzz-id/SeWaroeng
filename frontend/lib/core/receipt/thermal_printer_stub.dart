import 'thermal_printer_client.dart';

Future<ThermalPrintResult> sendEscPosToLanPrinter({
  required String host,
  int port = 9100,
  required List<int> bytes,
}) async {
  return const ThermalPrintResult(
    success: false,
    message:
        'Koneksi socket LAN langsung hanya tersedia di aplikasi Desktop/Android. Gunakan Salin / Cetak Browser.',
  );
}
