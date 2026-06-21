/// Reproduction & verification for GHSA-8fgg-5v78-6g76
///
/// Bug: `f64::read_bytes_default_be` called `u64::from_le_bytes` instead of
///      `u64::from_be_bytes`, so big-endian f64 deserialization silently
///      produced the wrong value. write → read round-trips were broken,
///      and any protocol / file format that relied on BE f64 decoding via
///      byte_struct would interpret data incorrectly.
///
/// Fix: Changed `u64::from_le_bytes` to `u64::from_be_bytes` in
///      `f64::read_bytes_default_be` (byte_struct/src/lib.rs).
///
/// How to run:
///     cargo test -p tests -- repro_ghsa_8fgg
///
/// Expected output after fix:
///     All tests PASS — the round-trip now works correctly.
/// Expected output on the vulnerable version (before fix):
///     The round-trip test FAILS — the value read back differs from the
///     value that was written because the bytes are swapped.

use byte_struct::*;

/// Direct round-trip: write a known f64 as big-endian, read it back.
/// On the buggy code the read value will differ because from_le_bytes
/// is used instead of from_be_bytes.
#[test]
fn repro_ghsa_8fgg_f64_be_roundtrip_broken() {
    let original: f64 = 1.0_f64;

    // write_bytes_default_be is correct: uses to_bits().to_be_bytes()
    let mut buf = [0u8; 8];
    original.write_bytes_default_be(&mut buf);

    // Expected big-endian bytes for 1.0 (bits = 0x3FF0_0000_0000_0000)
    assert_eq!(buf, [0x3F, 0xF0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        "write_bytes_default_be should produce correct BE bytes");

    // read_bytes_default_be is BUGGY: uses u64::from_le_bytes
    let decoded = f64::read_bytes_default_be(&buf);

    // This assertion WILL FAIL on the vulnerable code, proving the bug.
    // The buggy code interprets the BE bytes in LE order, yielding a
    // completely different f64 (~3.04e-319 instead of 1.0).
    assert_eq!(
        decoded, original,
        "BUG: f64 BE round-trip is broken. \
         Wrote {original} but read back {decoded}. \
         read_bytes_default_be incorrectly uses u64::from_le_bytes."
    );
}

/// Show the concrete wrong value produced by the bug.
#[test]
fn repro_ghsa_8fgg_f64_be_wrong_value() {
    // The BE encoding of PI
    let pi: f64 = core::f64::consts::PI;
    let mut buf = [0u8; 8];
    pi.write_bytes_default_be(&mut buf);

    let decoded = f64::read_bytes_default_be(&buf);

    // On the buggy code, decoded != pi. Print for diagnosis.
    if (decoded - pi).abs() > f64::EPSILON {
        // Bug is present — this branch is expected on the vulnerable version
        panic!(
            "GHSA-8fgg-5v78-6g76 confirmed: \
             wrote PI ({pi:.20}) as BE bytes {buf:02x?}, \
             but read_bytes_default_be decoded {decoded:.20e} instead."
        );
    }
}

/// Struct-level reproduction: a BE struct containing an f64 field.
#[derive(ByteStruct, PartialEq, Debug)]
#[byte_struct_be]
struct BePayload {
    value: f64,
}

#[test]
fn repro_ghsa_8fgg_struct_be_f64_roundtrip() {
    let original = BePayload { value: 42.0 };
    let mut buf = [0u8; BePayload::BYTE_LEN];
    original.write_bytes(&mut buf);
    let decoded = BePayload::read_bytes(&buf);

    assert_eq!(
        decoded, original,
        "BUG: struct-level BE f64 round-trip broken. \
         Wrote {original:?}, read back {decoded:?}."
    );
}
