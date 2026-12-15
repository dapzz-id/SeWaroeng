import 'file_saver.dart';

Future<SavedFileResult> saveBytes({
  required String filename,
  required List<int> bytes,
  String mimeType = 'application/octet-stream',
}) async {
  return SavedFileResult(
    success: true,
    message: 'File $filename siap (${bytes.length} bytes).',
  );
}
