// ignore_for_file: deprecated_member_use, avoid_web_libraries_in_flutter
import 'dart:html' as html;

const String _kSidebarScrollKey = 'sewaroeng_sidebar_scroll_offset';

double? readWebSidebarOffset() {
  try {
    final raw = html.window.sessionStorage[_kSidebarScrollKey];
    if (raw == null || raw.isEmpty) return null;
    final parsed = double.tryParse(raw);
    if (parsed == null || parsed.isNaN || parsed.isInfinite) return null;
    return parsed;
  } catch (_) {
    return null;
  }
}

void writeWebSidebarOffset(double offset) {
  try {
    html.window.sessionStorage[_kSidebarScrollKey] = offset.toStringAsFixed(1);
  } catch (_) {}
}

void clearWebSidebarOffset() {
  try {
    html.window.sessionStorage.remove(_kSidebarScrollKey);
  } catch (_) {}
}
