import 'dart:io';
import 'thermal_printer_client.dart';

Future<ThermalPrintResult> sendEscPosToLanPrinter({
  required String host,
  int port = 9100,
  required List<int> bytes,
}) async {
  final cleanHost = host.trim();
  if (cleanHost.isEmpty) {
    return const ThermalPrintResult(
      success: false,
      message: 'Alamat IP printer belum diisi.',
    );
  }
  Socket? socket;
  try {
    socket = await Socket.connect(
      cleanHost,
      port,
      timeout: const Duration(seconds: 4),
    );
    socket.add(bytes);
    await socket.flush();
    return ThermalPrintResult(
      success: true,
      message: 'Struk ESC/POS berhasil dikirim ke printer $cleanHost:$port.',
    );
  } catch (e) {
    return ThermalPrintResult(
      success: false,
      message: 'Gagal terhubung ke printer $cleanHost:$port ($e).',
    );
  } finally {
    await socket?.close();
  }
}
