#![forbid(unsafe_code)]
//! Fuzz targets and deterministic corpus regression runners for the three untrusted guest parsers:
//! 1. Guest path normalization (`wasiverse_wasi_p1::path::resolve_guest_path`)
//! 2. ZIP archive reader (`wasiverse_wasi_p1::ZipFs`)
//! 3. Host Door framing & bounds enforcement (`wasiverse_core::SandboxEngine`)

use wasiverse_core::SandboxEngine;
use wasiverse_core::cache::CacheConfig;
use wasiverse_core::config::{PoolConfig, RunConfig};
use wasiverse_core::epoch::EpochTicker;
use wasiverse_core::step::{HostReply, HostRequest};
use wasiverse_wasi_p1::path::resolve_guest_path;
use wasiverse_wasi_p1::{AccessMode, FdFlags, HandleFs, OpenFlags, StagedByteBudget, ZipFs};

/// Fuzz target 1: guest path normalization must never panic, never return `..` or leading `/`,
/// and must respect the 4 KiB path length and 255-byte component limits on arbitrary byte slices.
pub fn fuzz_path_resolve(data: &[u8]) {
    let nested = vec!["/work/nested".to_string()];
    for (dir_rel, children) in [
        ("", &[][..]),
        ("", nested.as_slice()),
        ("sub/dir", &[][..]),
        ("a/b/c", nested.as_slice()),
    ] {
        if let Ok(resolved) = resolve_guest_path("/work", dir_rel, data, children) {
            assert!(
                !resolved.rel.starts_with('/'),
                "normalized relative path must not start with '/': {:?}",
                resolved.rel
            );
            assert!(
                resolved.guest_abs.starts_with("/work"),
                "guest_abs escaped mount root: {:?}",
                resolved.guest_abs
            );
            assert!(
                resolved.guest_abs.len() <= 4096,
                "guest_abs exceeded 4096 bytes: {}",
                resolved.guest_abs.len()
            );
            for comp in resolved.rel.split('/').filter(|c| !c.is_empty()) {
                assert!(comp != "." && comp != "..", "dot segment leaked: {comp:?}");
                assert!(
                    comp.len() <= 255,
                    "component exceeded 255 bytes: {}",
                    comp.len()
                );
                assert!(!comp.contains('\0'), "NUL byte leaked");
                assert!(!comp.contains('\\'), "backslash leaked");
            }
        }
    }
}

/// Fuzz target 2: `ZipFs::from_bytes` and member reads must never panic or exceed the shared
/// staged byte budget on arbitrary/malformed/adversarial ZIP byte streams.
pub fn fuzz_zip_fs(data: &[u8]) {
    let budget = StagedByteBudget::new(256 * 1024);
    if let Ok(zfs) = ZipFs::from_bytes_with_budget(data.to_vec(), budget.clone()) {
        if let Ok(root) = zfs.open(
            "",
            true,
            false,
            OpenFlags::default(),
            AccessMode::ReadOnly,
            FdFlags::default(),
        ) {
            if let Ok(page) = zfs.readdir_page(root.handle, None, 32) {
                for entry in page.entries.iter().take(8) {
                    if let Ok(h) = zfs.open(
                        &entry.name,
                        false,
                        false,
                        OpenFlags::default(),
                        AccessMode::ReadOnly,
                        FdFlags::default(),
                    ) {
                        let _ = zfs.read_at(h.handle, 0, 4096);
                        let _ = zfs.close(h.handle, false);
                    }
                }
            }
            let _ = zfs.close(root.handle, false);
        }
        assert!(
            budget.used() <= 256 * 1024,
            "ZipFs exceeded shared staged budget: {}",
            budget.used()
        );
    }
}

/// Fuzz target 3: Host Door calls with fuzzed `(req_ptr, req_len, out_ptr, out_len)` arguments
/// must never panic, never read out of bounds, and always leave the single-slot pool reusable.
pub fn fuzz_host_door(data: &[u8]) {
    if data.len() < 16 {
        return;
    }
    let req_ptr = i32::from_le_bytes(data[0..4].try_into().unwrap());
    let req_len = i32::from_le_bytes(data[4..8].try_into().unwrap());
    let out_ptr = i32::from_le_bytes(data[8..12].try_into().unwrap());
    let out_len = i32::from_le_bytes(data[12..16].try_into().unwrap());

    let wat_src = format!(
        r#"(module
          (import "wasiverse_host" "call" (func $door (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (func (export "host_alloc") (param i32) (result i32) (i32.const 4096))
          (func (export "_start")
            (drop (call $door (i32.const {req_ptr}) (i32.const {req_len}) (i32.const {out_ptr}) (i32.const {out_len})))
          )
        )"#
    );
    let wasm = wat::parse_str(&wat_src).expect("valid fuzz wat");
    let engine = SandboxEngine::with_ticker(
        PoolConfig::single_slot(),
        CacheConfig {
            dir: None,
            ..CacheConfig::default()
        },
        EpochTicker::manual(),
    )
    .expect("fuzz sandbox engine");
    let cfg = RunConfig {
        host_door_enabled: true,
        max_host_request_bytes: Some(256),
        fuel_limit: Some(50_000),
        ..RunConfig::default()
    };
    let _ = engine.run_wasm(&wasm, cfg, |seq, req| match req {
        HostRequest::ToolCall { frame } => {
            assert!(
                frame.len() <= 256,
                "door frame exceeded cap: {}",
                frame.len()
            );
            HostReply::ToolCall {
                seq,
                response: Some(b"ok".to_vec()),
            }
        }
        _ => HostReply::Slept { seq },
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    struct XorShift64(u64);
    impl XorShift64 {
        fn next_u64(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }
        fn fill_bytes(&mut self, buf: &mut [u8]) {
            for chunk in buf.chunks_mut(8) {
                let b = self.next_u64().to_le_bytes();
                chunk.copy_from_slice(&b[..chunk.len()]);
            }
        }
    }

    #[test]
    fn deterministic_corpus_fuzz_path_resolve() {
        let seeds: &[&[u8]] = &[
            b"",
            b"/",
            b".",
            b"..",
            b"../etc/passwd",
            b"a/../../b",
            b"a//b///c/.",
            b"bad\0null",
            b"win\\slash",
            b"colon:name",
            b"CON",
            b"nul.txt",
            &[b'a'; 300],
            &[b'/'; 5000],
        ];
        for s in seeds {
            fuzz_path_resolve(s);
        }
        let mut rng = XorShift64(0xdead_beef_cafe_1234);
        let mut buf = vec![0u8; 512];
        for i in 0..4000 {
            let len = (rng.next_u64() as usize) % (buf.len() + 1);
            rng.fill_bytes(&mut buf[..len]);
            if i % 3 == 0 {
                // Inject structured path separators and dots to stress normalization branches.
                for b in &mut buf[..len] {
                    *b = match *b % 8 {
                        0 => b'/',
                        1 => b'.',
                        2 => b'\\',
                        3 => b':',
                        4 => 0,
                        _ => b'a' + (*b % 26),
                    };
                }
            }
            fuzz_path_resolve(&buf[..len]);
        }
    }

    #[test]
    fn deterministic_corpus_fuzz_zip_fs() {
        let seeds: &[&[u8]] = &[
            b"",
            b"PK\x03\x04",
            b"PK\x05\x06\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00",
            &[0xff; 256],
        ];
        for s in seeds {
            fuzz_zip_fs(s);
        }
        let mut rng = XorShift64(0x1234_5678_9abc_def0);
        let mut buf = vec![0u8; 256];
        for _ in 0..1000 {
            let len = (rng.next_u64() as usize) % (buf.len() + 1);
            rng.fill_bytes(&mut buf[..len]);
            if len >= 4 {
                buf[0..4].copy_from_slice(b"PK\x03\x04");
            }
            fuzz_zip_fs(&buf[..len]);
        }
    }

    #[test]
    fn deterministic_corpus_fuzz_host_door() {
        let edge_cases: &[[i32; 4]] = &[
            [0, 0, 128, 132],
            [0, 16, 128, 132],
            [0, 1024, 128, 132],   // oversize > 256 cap
            [65530, 32, 128, 132], // OOB request
            [0, 16, 65534, 132],   // OOB out_ptr
            [0, 16, 128, 65534],   // OOB out_len
            [-1, -1, -1, -1],      // wraparound i32::MAX / unsigned max
            [i32::MAX, i32::MAX, 128, 132],
            [0, 16, 129, 132], // unaligned out_ptr
        ];
        for case in edge_cases {
            let mut raw = Vec::with_capacity(16);
            for v in case {
                raw.extend_from_slice(&v.to_le_bytes());
            }
            fuzz_host_door(&raw);
        }
        let mut rng = XorShift64(0xfeed_face_0001_0002);
        let mut buf = [0u8; 16];
        for _ in 0..32 {
            rng.fill_bytes(&mut buf);
            fuzz_host_door(&buf);
        }
    }
}
