import 'file_saver_stub.dart'
    if (dart.library.io) 'file_saver_io.dart'
    if (dart.library.html) 'file_saver_web.dart' as impl;

class SavedFileResult {
  final bool success;
  final String message;
  final String? filePath;

  const SavedFileResult({
    required this.success,
    required this.message,
    this.filePath,
  });
}

class FileSaver {
  FileSaver._();

  static Future<SavedFileResult> saveBytes({
    required String filename,
    required List<int> bytes,
    String mimeType = 'application/octet-stream',
  }) {
    return impl.saveBytes(
      filename: filename,
      bytes: bytes,
      mimeType: mimeType,
    );
  }
}
