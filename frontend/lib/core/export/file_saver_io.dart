import 'dart:io';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
import 'file_saver.dart';

Future<SavedFileResult> saveBytes({
  required String filename,
  required List<int> bytes,
  String mimeType = 'application/octet-stream',
}) async {
  try {
    Directory? targetDir;
    try {
      targetDir = await getDownloadsDirectory();
    } catch (_) {
      targetDir = null;
    }
    targetDir ??= await getApplicationDocumentsDirectory();

    final safeName = filename.replaceAll(RegExp(r'[^a-zA-Z0-9._-]'), '_');
    final file = File(p.join(targetDir.path, safeName));
    await file.writeAsBytes(bytes, flush: true);

    return SavedFileResult(
      success: true,
      filePath: file.path,
      message: 'Laporan berhasil disimpan ke ${file.path}',
    );
  } catch (e) {
    return SavedFileResult(
      success: false,
      message: 'Gagal menyimpan file laporan: $e',
    );
  }
}
