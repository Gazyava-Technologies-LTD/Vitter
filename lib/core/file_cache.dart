import 'dart:io';

import 'package:material_ui/material_ui.dart';

/// In-memory memoized `File.existsSync()` and `ResizeImage` helper so `build()`
/// methods never perform synchronous NTFS syscalls or decode 4K bitmaps for 44px avatars.
class FileMediaCache {
  FileMediaCache._();

  static final Map<String, bool> _exists = {};

  static bool exists(String path) {
    if (path.isEmpty) return false;
    final cached = _exists[path];
    if (cached != null) return cached;
    final ok = File(path).existsSync();
    if (_exists.length > 4096) {
      _exists.clear();
    }
    _exists[path] = ok;
    return ok;
  }

  static void markExists(String path) {
    if (path.isNotEmpty) _exists[path] = true;
  }

  static void invalidate(String path) {
    if (path.isNotEmpty) _exists.remove(path);
  }

  static void clear() => _exists.clear();

  /// Returns a memory-bounded `ImageProvider` decoded at `cacheWidth` pixels
  /// instead of full multi-megapixel source resolution.
  static ImageProvider resizedFileImage(String path, {required int cacheWidth}) {
    return ResizeImage.resizeIfNeeded(
      cacheWidth,
      null,
      FileImage(File(path)),
    );
  }
}
