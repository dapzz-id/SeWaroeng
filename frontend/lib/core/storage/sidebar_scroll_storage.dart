import 'sidebar_scroll_storage_io.dart'
    if (dart.library.html) 'sidebar_scroll_storage_web.dart' as impl;

/// Persists sidebar scroll offset across route transitions and web page refreshes.
class SidebarScrollStorage {
  SidebarScrollStorage._();

  static double _inMemoryOffset = 0.0;

  static double readOffset() {
    final stored = impl.readWebSidebarOffset();
    if (stored != null && stored >= 0) {
      _inMemoryOffset = stored;
    }
    return _inMemoryOffset;
  }

  static void saveOffset(double offset) {
    final clamped = offset < 0 ? 0.0 : offset;
    _inMemoryOffset = clamped;
    impl.writeWebSidebarOffset(clamped);
  }

  static void clearOffset() {
    _inMemoryOffset = 0.0;
    impl.clearWebSidebarOffset();
  }
}
