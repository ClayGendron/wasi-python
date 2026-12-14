//! Rust staticlib exported over a minimal C ABI to QuickJS-ng inside `guests/js`:
//! OXC TypeScript/JSX transpilation, TOML/YAML parsing, zlib compression, crypto hashing,
//! glob matching, and semver comparison.

mod crypto_zlib;
mod formats;
mod transpile;

use std::slice;

/// Allocate a Rust-owned byte buffer returned to C via `(out_ptr, out_len)`.
fn return_bytes(bytes: Vec<u8>, out_ptr: *mut *mut u8, out_len: *mut usize) {
    let mut boxed = bytes.into_boxed_slice();
    let len = boxed.len();
    let ptr = boxed.as_mut_ptr();
    std::mem::forget(boxed);
    // SAFETY: Caller guarantees valid non-null output pointers.
    unsafe {
        *out_ptr = ptr;
        *out_len = len;
    }
}

/// Read a raw C byte slice safely, returning an empty slice when `len == 0` or `ptr.is_null()`.
///
/// # Safety
/// Caller must ensure `ptr` is valid for `len` bytes when `len > 0`.
unsafe fn slice_from_raw<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if len == 0 || ptr.is_null() {
        &[]
    } else {
        // SAFETY: Validated by caller precondition.
        unsafe { slice::from_raw_parts(ptr, len) }
    }
}

/// Free a byte buffer previously returned by a `wasiverse_js_*` export.
///
/// # Safety
/// `ptr` and `len` must match a live allocation returned via `out_ptr`/`out_len`, or `ptr` must be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasiverse_js_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        // SAFETY: Pointer and length originated from `return_bytes`.
        unsafe {
            let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len));
        }
    }
}

/// Transpile TypeScript or JSX source into JavaScript using OXC.
///
/// # Safety
/// Input pointers must be valid for their given lengths, and `out_ptr`/`out_len` must be valid writable pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasiverse_js_transpile_ts(
    src_ptr: *const u8,
    src_len: usize,
    fname_ptr: *const u8,
    fname_len: usize,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    // SAFETY: C host passes valid slices for the duration of the call.
    let src = unsafe { slice_from_raw(src_ptr, src_len) };
    // SAFETY: C host passes valid slices for the duration of the call.
    let fname = unsafe { slice_from_raw(fname_ptr, fname_len) };
    let Ok(src_str) = std::str::from_utf8(src) else {
        return_bytes(b"source is not valid UTF-8".to_vec(), out_ptr, out_len);
        return 1;
    };
    let fname_str = std::str::from_utf8(fname).unwrap_or("input.ts");
    match transpile::transpile_ts(src_str, fname_str) {
        Ok(js) => {
            return_bytes(js.into_bytes(), out_ptr, out_len);
            0
        }
        Err(msg) => {
            return_bytes(msg.into_bytes(), out_ptr, out_len);
            1
        }
    }
}

/// Parse TOML text and return a JSON string buffer.
///
/// # Safety
/// `src_ptr` must be valid for `src_len` bytes, and `out_ptr`/`out_len` must be valid writable pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasiverse_js_parse_toml(
    src_ptr: *const u8,
    src_len: usize,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    // SAFETY: C host passes valid slices for the duration of the call.
    let src = unsafe { slice_from_raw(src_ptr, src_len) };
    match formats::parse_toml_to_json(src) {
        Ok(json) => {
            return_bytes(json.into_bytes(), out_ptr, out_len);
            0
        }
        Err(msg) => {
            return_bytes(msg.into_bytes(), out_ptr, out_len);
            1
        }
    }
}

/// Parse YAML text using `yaml-rust2` and return a JSON string buffer.
///
/// # Safety
/// `src_ptr` must be valid for `src_len` bytes, and `out_ptr`/`out_len` must be valid writable pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasiverse_js_parse_yaml(
    src_ptr: *const u8,
    src_len: usize,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    // SAFETY: C host passes valid slices for the duration of the call.
    let src = unsafe { slice_from_raw(src_ptr, src_len) };
    match formats::parse_yaml_to_json(src) {
        Ok(json) => {
            return_bytes(json.into_bytes(), out_ptr, out_len);
            0
        }
        Err(msg) => {
            return_bytes(msg.into_bytes(), out_ptr, out_len);
            1
        }
    }
}

/// Compress or decompress bytes with gzip/deflate via `flate2`.
///
/// # Safety
/// `data_ptr` must be valid for `data_len` bytes, and `out_ptr`/`out_len` must be valid writable pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasiverse_js_zlib(
    mode: i32,
    data_ptr: *const u8,
    data_len: usize,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    // SAFETY: C host passes valid slices for the duration of the call.
    let data = unsafe { slice_from_raw(data_ptr, data_len) };
    match crypto_zlib::run_zlib(mode, data) {
        Ok(bytes) => {
            return_bytes(bytes, out_ptr, out_len);
            0
        }
        Err(msg) => {
            return_bytes(msg.into_bytes(), out_ptr, out_len);
            1
        }
    }
}

/// Compute MD5, SHA-256, SHA-512, HMAC, or 64-bit FNV-1a hashes.
///
/// # Safety
/// `key_ptr` and `data_ptr` must be valid for their given lengths, and `out_ptr`/`out_len` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasiverse_js_hash(
    alg: i32,
    key_ptr: *const u8,
    key_len: usize,
    data_ptr: *const u8,
    data_len: usize,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    // SAFETY: C host passes valid slices for the duration of the call.
    let key = unsafe { slice_from_raw(key_ptr, key_len) };
    // SAFETY: C host passes valid slices for the duration of the call.
    let data = unsafe { slice_from_raw(data_ptr, data_len) };
    match crypto_zlib::run_hash(alg, key, data) {
        Ok(bytes) => {
            return_bytes(bytes, out_ptr, out_len);
            0
        }
        Err(msg) => {
            return_bytes(msg.into_bytes(), out_ptr, out_len);
            1
        }
    }
}

/// Match a glob pattern against a path string.
///
/// # Safety
/// `pat_ptr` and `text_ptr` must be valid for `pat_len` and `text_len` bytes respectively.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasiverse_js_glob_match(
    pat_ptr: *const u8,
    pat_len: usize,
    text_ptr: *const u8,
    text_len: usize,
) -> i32 {
    // SAFETY: C host passes valid slices for the duration of the call.
    let pat = unsafe { slice_from_raw(pat_ptr, pat_len) };
    // SAFETY: C host passes valid slices for the duration of the call.
    let text = unsafe { slice_from_raw(text_ptr, text_len) };
    let (Ok(p), Ok(t)) = (std::str::from_utf8(pat), std::str::from_utf8(text)) else {
        return 0;
    };
    i32::from(formats::glob_match(p, t))
}

/// Compare or test semver range satisfaction.
///
/// # Safety
/// `a_ptr` and `b_ptr` must be valid for `a_len` and `b_len` bytes respectively.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasiverse_js_semver(
    op: i32,
    a_ptr: *const u8,
    a_len: usize,
    b_ptr: *const u8,
    b_len: usize,
) -> i32 {
    // SAFETY: C host passes valid slices for the duration of the call.
    let a = unsafe { slice_from_raw(a_ptr, a_len) };
    // SAFETY: C host passes valid slices for the duration of the call.
    let b = unsafe { slice_from_raw(b_ptr, b_len) };
    let (Ok(sa), Ok(sb)) = (std::str::from_utf8(a), std::str::from_utf8(b)) else {
        return 0;
    };
    formats::semver_op(op, sa, sb)
}
