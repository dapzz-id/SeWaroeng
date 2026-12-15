/// OWASP Top 10 & Big Tech client-side security validation utilities.
/// Provides strict input validation, open-redirect neutralization (A01),
/// password strength/policy evaluation (A07), and control-character sanitization (A03).
class SecurityValidator {
  SecurityValidator._();

  static const int minPasswordLength = 8;
  static const int maxPasswordLength = 128;
  static const int maxEmailLength = 254;
  static const int maxNameLength = 120;

  static final RegExp _emailRegex = RegExp(
    r'^[A-Za-z0-9.!#$%&*+/=?^_`{|}~-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+$',
  );
  static final RegExp _phoneRegex = RegExp(r'^(?:\+62|62|0)8[1-9][0-9]{6,11}$');
  static final RegExp _controlChars = RegExp(r'[\x00-\x1F\x7F]');
  static final RegExp _lowerCase = RegExp(r'[a-z]');
  static final RegExp _upperCase = RegExp(r'[A-Z]');
  static final RegExp _digit = RegExp(r'[0-9]');
  static final RegExp _symbol = RegExp(r'[^A-Za-z0-9]');

  /// Strips ASCII control characters & normalizes whitespace to prevent
  /// header/log injection and malformed payloads.
  static String sanitizeInput(String raw) {
    return raw.replaceAll(_controlChars, '').trim();
  }

  /// OWASP A01 — Open Redirect Prevention.
  /// Only permits safe internal absolute paths (e.g. `/dashboard`, `/pos`).
  /// Rejects external schemes (`https://`, `javascript:`), protocol-relative
  /// URLs (`//evil.com`), backslashes, and control characters.
  static String? sanitizeRedirectPath(String? rawPath) {
    if (rawPath == null) return null;
    final trimmed = rawPath.trim();
    if (trimmed.isEmpty) return null;
    if (_controlChars.hasMatch(trimmed)) return null;
    if (!trimmed.startsWith('/')) return null;
    if (trimmed.startsWith('//') || trimmed.startsWith('/\\')) return null;
    if (trimmed.contains('://') || trimmed.contains('\\')) return null;

    final parsed = Uri.tryParse(trimmed);
    if (parsed == null || parsed.hasScheme || parsed.hasAuthority) return null;
    if (parsed.path.isEmpty || !parsed.path.startsWith('/')) return null;
    return parsed.path;
  }

  static String? validateName(String? raw) {
    final value = sanitizeInput(raw ?? '');
    if (value.isEmpty) {
      return 'Harap masukkan nama lengkap Anda.';
    }
    if (value.length < 2) {
      return 'Nama minimal terdiri dari 2 karakter.';
    }
    if (value.length > maxNameLength) {
      return 'Nama terlalu panjang (maksimal $maxNameLength karakter).';
    }
    return null;
  }

  static String? validateEmail(String? raw) {
    final value = sanitizeInput(raw ?? '').toLowerCase();
    if (value.isEmpty) {
      return 'Harap masukkan alamat email Anda.';
    }
    if (value.length > maxEmailLength || !_emailRegex.hasMatch(value)) {
      return 'Format alamat email tidak valid.';
    }
    return null;
  }

  static String? validateOptionalIndonesianPhone(String? raw) {
    final value = sanitizeInput(raw ?? '').replaceAll(RegExp(r'[\s\-]'), '');
    if (value.isEmpty) return null;
    if (!_phoneRegex.hasMatch(value)) {
      return 'Format nomor HP tidak valid (contoh: 08123456789).';
    }
    return null;
  }

  static String? validateLoginIdentity(String? raw) {
    final value = sanitizeInput(raw ?? '');
    if (value.isEmpty) {
      return 'Harap masukkan email atau nomor HP.';
    }
    if (value.length > maxEmailLength) {
      return 'Email atau nomor HP terlalu panjang.';
    }
    return null;
  }

  static String? validateLoginPassword(String? raw) {
    if (raw == null || raw.isEmpty) {
      return 'Harap masukkan kata sandi.';
    }
    if (raw.length > maxPasswordLength) {
      return 'Kata sandi melebihi batas panjang yang diizinkan.';
    }
    return null;
  }

  /// Evaluates password policy compliance (matches backend Argon2id + OWASP rules).
  static PasswordAssessment assessPassword(String password) {
    final hasMinLength = password.length >= minPasswordLength;
    final withinMaxLength = password.length <= maxPasswordLength;
    final hasLower = _lowerCase.hasMatch(password);
    final hasUpper = _upperCase.hasMatch(password);
    final hasDigit = _digit.hasMatch(password);
    final hasSymbol = _symbol.hasMatch(password);

    int score = 0;
    if (hasMinLength) score++;
    if (hasLower && hasUpper) score++;
    if (hasDigit) score++;
    if (hasSymbol || password.length >= 12) score++;

    return PasswordAssessment(
      hasMinLength: hasMinLength,
      withinMaxLength: withinMaxLength,
      hasLower: hasLower,
      hasUpper: hasUpper,
      hasDigit: hasDigit,
      hasSymbol: hasSymbol,
      score: score,
    );
  }

  static String? validateRegistrationPassword(String? raw) {
    final password = raw ?? '';
    if (password.isEmpty) {
      return 'Harap buat kata sandi.';
    }
    final check = assessPassword(password);
    if (!check.hasMinLength) {
      return 'Kata sandi minimal $minPasswordLength karakter.';
    }
    if (!check.withinMaxLength) {
      return 'Kata sandi maksimal $maxPasswordLength karakter.';
    }
    if (!check.hasUpper || !check.hasLower || !check.hasDigit) {
      return 'Gunakan kombinasi huruf besar, huruf kecil, dan angka.';
    }
    return null;
  }
}

class PasswordAssessment {
  final bool hasMinLength;
  final bool withinMaxLength;
  final bool hasLower;
  final bool hasUpper;
  final bool hasDigit;
  final bool hasSymbol;
  final int score; // 0..4

  const PasswordAssessment({
    required this.hasMinLength,
    required this.withinMaxLength,
    required this.hasLower,
    required this.hasUpper,
    required this.hasDigit,
    required this.hasSymbol,
    required this.score,
  });

  bool get isValid =>
      hasMinLength && withinMaxLength && hasLower && hasUpper && hasDigit;

  String get strengthLabel {
    if (score <= 1) return 'Lemah';
    if (score == 2) return 'Cukup';
    if (score == 3) return 'Baik';
    return 'Sangat Kuat';
  }
}
