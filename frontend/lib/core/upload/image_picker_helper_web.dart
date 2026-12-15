// ignore_for_file: deprecated_member_use, avoid_web_libraries_in_flutter
import 'dart:async';
import 'dart:html' as html;
import 'image_picker_helper.dart';

Future<PickedImageData?> pickSingleImage({required int maxBytes}) async {
  final completer = Completer<PickedImageData?>();
  final input = html.FileUploadInputElement()
    ..accept = 'image/jpeg,image/jpg,image/png,image/webp'
    ..style.display = 'none';

  input.onChange.listen((_) {
    final files = input.files;
    if (files == null || files.isEmpty) {
      if (!completer.isCompleted) completer.complete(null);
      input.remove();
      return;
    }

    final file = files.first;
    if (file.size > maxBytes) {
      if (!completer.isCompleted) {
        completer.completeError(
          Exception(
            'Ukuran file "${file.name}" melebihi batas 1,5 MB. Silakan kompres atau pilih foto lebih kecil.',
          ),
        );
      }
      input.remove();
      return;
    }

    final reader = html.FileReader();
    reader.onLoadEnd.listen((_) {
      final result = reader.result;
      if (result is String && result.startsWith('data:image/')) {
        if (!completer.isCompleted) {
          completer.complete(
            PickedImageData(
              filename: file.name,
              dataUrl: result,
              sizeBytes: file.size,
            ),
          );
        }
      } else if (!completer.isCompleted) {
        completer.completeError(
          Exception('Format gambar "${file.name}" tidak didukung (wajib JPG/PNG/WEBP).'),
        );
      }
      input.remove();
    });
    reader.onError.listen((_) {
      if (!completer.isCompleted) {
        completer.completeError(Exception('Gagal membaca berkas gambar.'));
      }
      input.remove();
    });
    reader.readAsDataUrl(file);
  });

  html.document.body?.append(input);
  input.click();
  return completer.future;
}
