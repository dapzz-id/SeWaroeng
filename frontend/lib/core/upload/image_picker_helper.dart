import 'image_picker_helper_io.dart'
    if (dart.library.html) 'image_picker_helper_web.dart' as impl;

class PickedImageData {
  final String filename;
  final String dataUrl;
  final int sizeBytes;

  const PickedImageData({
    required this.filename,
    required this.dataUrl,
    required this.sizeBytes,
  });
}

class ImagePickerHelper {
  ImagePickerHelper._();

  static const int maxBytes = 1500 * 1024; // ~1.5 MB per photo

  /// Optional test hook so widget tests can mock picking images cleanly.
  static Future<PickedImageData?> Function()? debugPickOverride;

  static Future<PickedImageData?> pickImage() async {
    if (debugPickOverride != null) {
      return debugPickOverride!();
    }
    return impl.pickSingleImage(maxBytes: maxBytes);
  }
}
