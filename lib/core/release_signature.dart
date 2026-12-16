import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart' as crypto;
import 'package:cryptography/cryptography.dart';
import 'package:flutter/foundation.dart';
import 'package:path/path.dart' as p;

/// Ed25519 release signature & SHA-256 verification ported 1:1 from Material Share.
///
/// Each GitHub Release ships:
/// - `SHA256SUMS`: standard `sha256sum` manifest for every release archive/installer
/// - `SHA256SUMS.sig`: base64-encoded 64-byte raw Ed25519 signature over the exact bytes of `SHA256SUMS`
class ReleaseSignature {
  ReleaseSignature._();

  static const sumsName = 'SHA256SUMS';
  static const signatureName = 'SHA256SUMS.sig';

  /// Trusted Vitter Ed25519 public keys (32-byte raw keys, base64-encoded).
  @visibleForTesting
  static List<String> publicKeys = const [
    'dTQEwleiNSk49V3Sx+Gh5PWPC4tveiTuyVX8p75EHL0=',
  ];

  static Map<String, dynamic>? findAsset(
    List<Map<String, dynamic>> assets,
    String wantedName,
  ) {
    final lower = wantedName.toLowerCase();
    for (final asset in assets) {
      if ((asset['name'] as String? ?? '').toLowerCase() == lower) {
        return asset;
      }
    }
    return null;
  }

  /// Verifies that [signatureB64] is a valid 64-byte Ed25519 signature over [sumsBytes]
  /// produced by one of [publicKeys].
  static Future<bool> verify(List<int> sumsBytes, String signatureB64) async {
    final List<int> sigBytes;
    try {
      sigBytes = base64.decode(signatureB64.trim());
    } on FormatException {
      return false;
    }
    if (sigBytes.length != 64) return false;

    final algorithm = Ed25519();
    for (final keyB64 in publicKeys) {
      final List<int> keyBytes;
      try {
        keyBytes = base64.decode(keyB64.trim());
      } on FormatException {
        continue;
      }
      if (keyBytes.length != 32) continue;

      final pubKey = SimplePublicKey(keyBytes, type: KeyPairType.ed25519);
      final ok = await algorithm.verify(
        sumsBytes,
        signature: Signature(sigBytes, publicKey: pubKey),
      );
      if (ok) return true;
    }
    return false;
  }

  /// Extracts the lowercase 64-char SHA-256 hex digest for [assetName] from a `SHA256SUMS` file.
  static String? parseExpectedSha256(String sumsText, String assetName) {
    final wanted = p.basename(assetName).toLowerCase();
    final lineRe = RegExp(r'^([0-9a-fA-F]{64})\s+\*?(.+?)\s*$');
    for (final rawLine in sumsText.split(RegExp(r'\r?\n'))) {
      final line = rawLine.trim();
      if (line.isEmpty || line.startsWith('#')) continue;
      final m = lineRe.firstMatch(line);
      if (m == null) continue;
      final hash = m.group(1)!.toLowerCase();
      final name = p.basename(m.group(2)!).toLowerCase();
      if (name == wanted) return hash;
    }
    return null;
  }

  /// Streams [file] and verifies its SHA-256 digest matches [expectedHex].
  static Future<bool> verifyFileSha256(File file, String expectedHex) async {
    final digest = await crypto.sha256.bind(file.openRead()).first;
    return digest.toString().toLowerCase() == expectedHex.trim().toLowerCase();
  }
}
