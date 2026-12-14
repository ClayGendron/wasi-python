#![forbid(unsafe_code)]
//! Comprehensive single-slot crash containment (all 12 cases), hostile-guest defense, import
//! allowlist, Host Door bounds, grant-overlap cache refusal, and weak EpochTicker tests.

use std::sync::Arc;
use tempfile::TempDir;
use wasiverse_core::SandboxEngine;
use wasiverse_core::cache::{CacheConfig, VerifiedCompiledBytes};
use wasiverse_core::config::{
    Entrypoint, HostGrant, OutputConfig, PoolConfig, RunConfig, SessionConfig,
};
use wasiverse_core::door::{DOOR_HOST_FAULT, DOOR_NO_HOST, DOOR_OK};
use wasiverse_core::epoch::EpochTicker;
use wasiverse_core::error::{CoreError, Termination};
use wasiverse_core::grants::{
    GrantJudgeContext, check_snapshot_dir_against_writable_grants, judge_host_grants,
};
use wasiverse_core::session::{ShutdownOutcome, TurnConfig};
use wasiverse_core::step::{HostReply, HostRequest, Step, StepPhase};
use wasiverse_core::wasi_p1::{
    FileStat, FileType, FsError, FsReply, FsRequest, MountBackend, MountSpec, OpenedHandle,
};
use wasiverse_manifest::sha256_hex;

fn test_engine(ticker: EpochTicker) -> SandboxEngine {
    SandboxEngine::with_ticker(
        PoolConfig::single_slot(),
        CacheConfig {
            dir: None,
            ..CacheConfig::default()
        },
        ticker,
    )
    .expect("single-slot sandbox engine")
}

fn verify_slot_reusable(sandbox: &SandboxEngine) {
    let ok_wasm = wat::parse_str(r#"(module (func (export "_start")))"#).unwrap();
    let res = sandbox
        .run_wasm(
            &ok_wasm,
            RunConfig {
                entrypoint: Entrypoint::Command,
                ..RunConfig::default()
            },
            |seq, _| HostReply::Slept { seq },
        )
        .expect("slot must remain usable after crash");
    assert_eq!(res.termination, Termination::Exited(0));
}

#[test]
fn twelve_single_slot_crash_containment_cases() {
    let ticker = EpochTicker::manual();
    let sandbox = test_engine(ticker.clone());

    // Case 1: unreachable trap
    let w1 = wat::parse_str(r#"(module (func (export "_start") unreachable))"#).unwrap();
    let r1 = sandbox
        .run_wasm(&w1, RunConfig::default(), |seq, _| HostReply::Slept { seq })
        .unwrap();
    assert!(matches!(r1.termination, Termination::Trap(_)));
    verify_slot_reusable(&sandbox);

    // Case 2: integer divide by zero
    let w2 = wat::parse_str(
        r#"(module (func (export "_start") (drop (i32.div_s (i32.const 1) (i32.const 0)))))"#,
    )
    .unwrap();
    let r2 = sandbox
        .run_wasm(&w2, RunConfig::default(), |seq, _| HostReply::Slept { seq })
        .unwrap();
    assert_eq!(
        r2.termination.trapped_string().as_deref(),
        Some("integer divide by zero")
    );
    verify_slot_reusable(&sandbox);

    // Case 3: out-of-bounds memory access
    let w3 = wat::parse_str(
        r#"(module (memory (export "memory") 1) (func (export "_start") (drop (i32.load (i32.const 70000)))))"#,
    )
    .unwrap();
    let r3 = sandbox
        .run_wasm(&w3, RunConfig::default(), |seq, _| HostReply::Slept { seq })
        .unwrap();
    assert_eq!(
        r3.termination.trapped_string().as_deref(),
        Some("out of bounds memory access")
    );
    verify_slot_reusable(&sandbox);

    // Case 4: stack overflow via unbounded recursion
    let w4 = wat::parse_str(r#"(module (func $f (call $f)) (func (export "_start") (call $f)))"#)
        .unwrap();
    let r4 = sandbox
        .run_wasm(&w4, RunConfig::default(), |seq, _| HostReply::Slept { seq })
        .unwrap();
    assert_eq!(
        r4.termination.trapped_string().as_deref(),
        Some("stack overflow")
    );
    verify_slot_reusable(&sandbox);

    // Case 5: OutOfFuel in infinite loop (including fuel_slice yields)
    let w5 = wat::parse_str(r#"(module (func (export "_start") (loop $l (br $l))))"#).unwrap();
    let r5 = sandbox
        .run_wasm(
            &w5,
            RunConfig {
                fuel_limit: Some(50_000),
                fuel_slice: 10_000,
                ..RunConfig::default()
            },
            |seq, _| HostReply::Slept { seq },
        )
        .unwrap();
    assert_eq!(r5.termination, Termination::OutOfFuel);
    assert_eq!(
        r5.termination.trapped_string().as_deref(),
        Some("out of fuel")
    );
    assert_eq!(r5.fuel_used, Some(50_000));
    verify_slot_reusable(&sandbox);

    // Case 6: OutOfFuel inside host_alloc.call_async
    let w6 = wat::parse_str(
        r#"
        (module
          (import "wasiverse_host" "call" (func $door (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (func (export "host_alloc") (param i32) (result i32)
            (loop $spin (br $spin))
            (i32.const 1024))
          (func (export "_start")
            (drop (call $door (i32.const 0) (i32.const 4) (i32.const 16) (i32.const 20))))
        )"#,
    )
    .unwrap();
    let r6 = sandbox
        .run_wasm(
            &w6,
            RunConfig {
                host_door_enabled: true,
                fuel_limit: Some(25_000),
                fuel_slice: 5_000,
                ..RunConfig::default()
            },
            |seq, _| HostReply::ToolCall {
                seq,
                response: Some(b"reply".to_vec()),
            },
        )
        .unwrap();
    assert_eq!(r6.termination, Termination::OutOfFuel);
    verify_slot_reusable(&sandbox);

    // Case 7: Epoch interrupt (Deadline) triggered deterministically via EpochTicker::manual()
    let (m7, _) = sandbox.load_or_compile_wasm(&w5, None).unwrap();
    let pre7 = sandbox.prepare_module(&m7, false).unwrap();
    let mut mach7 = sandbox
        .start_step_machine(
            pre7,
            RunConfig {
                fuel_limit: None,
                fuel_slice: 10_000,
                deadline: Some(std::time::Duration::from_millis(20)),
                ..RunConfig::default()
            },
        )
        .unwrap();
    let first_step = mach7.step(None).unwrap();
    assert!(matches!(first_step, Step::Yielded { .. }));
    // Advance manual ticker past deadline ticks (0 wall-clock sleep).
    ticker.advance(5);
    let mut final_out = None;
    for _ in 0..10 {
        match mach7.step(None).unwrap() {
            Step::Done(out) => {
                final_out = Some(out);
                break;
            }
            Step::Yielded { .. } => {}
            Step::NeedsHost { .. } => panic!("unexpected host request"),
        }
    }
    let out7 = final_out.expect("deadline must fire");
    assert_eq!(out7.termination, Termination::Deadline);
    assert_eq!(out7.fuel_used, None);
    verify_slot_reusable(&sandbox);

    // Case 8: MemoryLimitExceeded via unbounded memory.grow -> unreachable on failure
    let w8 = wat::parse_str(
        r#"
        (module
          (memory (export "memory") 1)
          (func (export "_start")
            (if (i32.eq (memory.grow (i32.const 100)) (i32.const -1))
              (then unreachable)))
        )"#,
    )
    .unwrap();
    let r8 = sandbox
        .run_wasm(
            &w8,
            RunConfig {
                memory_bytes: Some(2 * 65536),
                ..RunConfig::default()
            },
            |seq, _| HostReply::Slept { seq },
        )
        .unwrap();
    assert_eq!(r8.termination, Termination::MemoryLimitExceeded);
    verify_slot_reusable(&sandbox);

    // Verify caught MemoryError does NOT get turned into MemoryLimitExceeded!
    let w8_caught = wat::parse_str(
        r#"
        (module
          (memory (export "memory") 1)
          (func (export "_start")
            (drop (memory.grow (i32.const 100))))
        )"#,
    )
    .unwrap();
    let r8_caught = sandbox
        .run_wasm(
            &w8_caught,
            RunConfig {
                memory_bytes: Some(2 * 65536),
                ..RunConfig::default()
            },
            |seq, _| HostReply::Slept { seq },
        )
        .unwrap();
    assert_eq!(r8_caught.termination, Termination::Exited(0));
    verify_slot_reusable(&sandbox);

    // Case 9: Uncaught Wasm EH exception (`throw` outside `try_table`)
    let w9 = wat::parse_str(
        r#"
        (module
          (tag $e)
          (func (export "_start") (throw $e))
        )"#,
    )
    .unwrap();
    let r9 = sandbox
        .run_wasm(&w9, RunConfig::default(), |seq, _| HostReply::Slept { seq })
        .unwrap();
    assert_eq!(r9.termination, Termination::UncaughtException);
    assert_eq!(
        r9.termination.trapped_string().as_deref(),
        Some("uncaught exception")
    );
    verify_slot_reusable(&sandbox);

    // Case 10: Trap inside host_alloc.call_async during a door call
    let w10 = wat::parse_str(
        r#"
        (module
          (import "wasiverse_host" "call" (func $door (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (func (export "host_alloc") (param i32) (result i32) unreachable)
          (func (export "_start")
            (drop (call $door (i32.const 0) (i32.const 4) (i32.const 16) (i32.const 20))))
        )"#,
    )
    .unwrap();
    let r10 = sandbox
        .run_wasm(
            &w10,
            RunConfig {
                host_door_enabled: true,
                ..RunConfig::default()
            },
            |seq, _| HostReply::ToolCall {
                seq,
                response: Some(b"ok".to_vec()),
            },
        )
        .unwrap();
    assert!(matches!(r10.termination, Termination::Trap(_)));
    verify_slot_reusable(&sandbox);

    // Case 11: proc_exit(42) and proc_exit(255) status masking
    for code in [42i32, 255i32, 300i32] {
        let w11 = wat::parse_str(format!(
            r#"(module
                (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
                (func (export "_start") (call $exit (i32.const {code}))))"#
        ))
        .unwrap();
        let r11 = sandbox
            .run_wasm(&w11, RunConfig::default(), |seq, _| HostReply::Slept {
                seq,
            })
            .unwrap();
        assert_eq!(r11.termination, Termination::Exited((code & 0xff) as u8));
    }
    verify_slot_reusable(&sandbox);

    // Case 12: Drop mid-suspend 100x on a 1-slot pool
    let w12 = wat::parse_str(
        r#"
        (module
          (import "wasiverse_host" "call" (func $door (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (func (export "host_alloc") (param i32) (result i32) (i32.const 1024))
          (func (export "_start")
            (drop (call $door (i32.const 0) (i32.const 2) (i32.const 16) (i32.const 20))))
        )"#,
    )
    .unwrap();
    let (m12, _) = sandbox.load_or_compile_wasm(&w12, None).unwrap();
    let pre12 = sandbox.prepare_module(&m12, true).unwrap();
    for _ in 0..100 {
        let mut mach = sandbox
            .start_step_machine(
                pre12.clone(),
                RunConfig {
                    host_door_enabled: true,
                    ..RunConfig::default()
                },
            )
            .unwrap();
        let step = mach.step(None).unwrap();
        assert!(matches!(step, Step::NeedsHost { .. }));
        drop(mach);
    }
    verify_slot_reusable(&sandbox);
}

#[test]
fn validate_imports_enforces_two_channel_wall() {
    let sandbox = test_engine(EpochTicker::manual());

    // Third-channel function import rejected
    let third_chan =
        wat::parse_str(r#"(module (import "evil" "escape" (func)) (func (export "_start")))"#)
            .unwrap();
    let err = sandbox
        .run_wasm(&third_chan, RunConfig::default(), |seq, _| {
            HostReply::Slept { seq }
        })
        .unwrap_err();
    assert!(matches!(err, CoreError::DisallowedImport { .. }));

    // Non-function imports (global, memory, table) rejected
    let mem_imp = wat::parse_str(
        r#"(module (import "wasi_snapshot_preview1" "memory" (memory 1)) (func (export "_start")))"#,
    )
    .unwrap();
    assert!(matches!(
        sandbox.run_wasm(&mem_imp, RunConfig::default(), |seq, _| HostReply::Slept {
            seq
        }),
        Err(CoreError::DisallowedImport { .. })
    ));

    // Host door rejected when not enabled
    let door_imp = wat::parse_str(
        r#"(module (import "wasiverse_host" "call" (func (param i32 i32 i32 i32) (result i32))) (func (export "_start")))"#,
    )
    .unwrap();
    assert!(matches!(
        sandbox.run_wasm(&door_imp, RunConfig::default(), |seq, _| HostReply::Slept {
            seq
        }),
        Err(CoreError::DisallowedImport { .. })
    ));
}

#[test]
fn host_door_enforces_precopy_cap_reentrancy_and_oob_bounds() {
    let sandbox = test_engine(EpochTicker::manual());

    // 1. Over-cap request returns HOST_FAULT (-2) with ZERO host invocations
    let over_cap = wat::parse_str(
        r#"
        (module
          (import "wasiverse_host" "call" (func $door (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (func (export "host_alloc") (param i32) (result i32) (i32.const 1024))
          (func (export "run") (result i32)
            (call $door (i32.const 0) (i32.const 200) (i32.const 16) (i32.const 20)))
        )"#,
    )
    .unwrap();
    let mut calls = 0usize;
    let out = sandbox
        .run_wasm(
            &over_cap,
            RunConfig {
                entrypoint: Entrypoint::NamedExport("run".to_string()),
                host_door_enabled: true,
                max_host_request_bytes: Some(100),
                ..RunConfig::default()
            },
            |seq, _| {
                calls += 1;
                HostReply::ToolCall {
                    seq,
                    response: Some(b"ok".to_vec()),
                }
            },
        )
        .unwrap();
    assert_eq!(calls, 0);
    assert_eq!(
        out.termination,
        Termination::Exited((DOOR_HOST_FAULT & 0xff) as u8)
    );

    // 2. Re-entrant door call inside host_alloc is refused with HOST_FAULT (-2)
    let reentrant = wat::parse_str(
        r#"
        (module
          (import "wasiverse_host" "call" (func $door (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (global $inner (mut i32) (i32.const 0))
          (func (export "host_alloc") (param i32) (result i32)
            (global.set $inner (call $door (i32.const 0) (i32.const 1) (i32.const 32) (i32.const 36)))
            (i32.const 1024))
          (func (export "run") (result i32)
            (drop (call $door (i32.const 0) (i32.const 4) (i32.const 16) (i32.const 20)))
            (global.get $inner))
        )"#,
    )
    .unwrap();
    let mut door_calls = 0usize;
    let out_re = sandbox
        .run_wasm(
            &reentrant,
            RunConfig {
                entrypoint: Entrypoint::NamedExport("run".to_string()),
                host_door_enabled: true,
                ..RunConfig::default()
            },
            |seq, _| {
                door_calls += 1;
                HostReply::ToolCall {
                    seq,
                    response: Some(b"hello".to_vec()),
                }
            },
        )
        .unwrap();
    assert_eq!(door_calls, 1);
    assert_eq!(
        out_re.termination,
        Termination::Exited((DOOR_HOST_FAULT & 0xff) as u8)
    );

    // 3. Out-of-bounds pointer returned by host_alloc is rejected safely
    let oob_alloc = wat::parse_str(
        r#"
        (module
          (import "wasiverse_host" "call" (func $door (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (func (export "host_alloc") (param i32) (result i32) (i32.const 65535))
          (func (export "run") (result i32)
            (call $door (i32.const 0) (i32.const 2) (i32.const 16) (i32.const 20)))
        )"#,
    )
    .unwrap();
    let out_oob = sandbox
        .run_wasm(
            &oob_alloc,
            RunConfig {
                entrypoint: Entrypoint::NamedExport("run".to_string()),
                host_door_enabled: true,
                ..RunConfig::default()
            },
            |seq, _| HostReply::ToolCall {
                seq,
                response: Some(b"12345".to_vec()),
            },
        )
        .unwrap();
    assert_eq!(
        out_oob.termination,
        Termination::Exited((DOOR_HOST_FAULT & 0xff) as u8)
    );

    // 4. Valid door roundtrip returns DOOR_OK (0)
    let good = wat::parse_str(
        r#"
        (module
          (import "wasiverse_host" "call" (func $door (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (func (export "host_alloc") (param i32) (result i32) (i32.const 1024))
          (func (export "run") (result i32)
            (call $door (i32.const 0) (i32.const 2) (i32.const 16) (i32.const 20)))
        )"#,
    )
    .unwrap();
    let out_ok = sandbox
        .run_wasm(
            &good,
            RunConfig {
                entrypoint: Entrypoint::NamedExport("run".to_string()),
                host_door_enabled: true,
                ..RunConfig::default()
            },
            |seq, req| {
                assert!(matches!(req, HostRequest::ToolCall { .. }));
                HostReply::ToolCall {
                    seq,
                    response: Some(b"pong".to_vec()),
                }
            },
        )
        .unwrap();
    assert_eq!(out_ok.termination, Termination::Exited(DOOR_OK as u8));
    assert_ne!(DOOR_NO_HOST, DOOR_OK);
}

#[test]
fn step_machine_protocol_violations_and_fuel_zero() {
    let sandbox = test_engine(EpochTicker::manual());
    let wasm = wat::parse_str(r#"(module (func (export "_start")))"#).unwrap();
    let (module, _) = sandbox.load_or_compile_wasm(&wasm, None).unwrap();
    let pre = sandbox.prepare_module(&module, false).unwrap();

    // fuel_limit = Some(0) exits immediately with OutOfFuel and fuel_used = Some(0)
    let mut mach = sandbox
        .start_step_machine(
            pre.clone(),
            RunConfig {
                fuel_limit: Some(0),
                ..RunConfig::default()
            },
        )
        .unwrap();
    assert_eq!(mach.phase(), StepPhase::Ready);
    // Replying when not awaiting host fails with ProtocolViolation
    assert!(matches!(
        mach.step(Some(HostReply::Slept { seq: 1 })),
        Err(CoreError::ProtocolViolation(_))
    ));
    let step = mach.step(None).unwrap();
    match step {
        Step::Done(out) => {
            assert_eq!(out.termination, Termination::OutOfFuel);
            assert_eq!(out.fuel_used, Some(0));
        }
        other => panic!("expected Done, got {other:?}"),
    }
    assert_eq!(mach.phase(), StepPhase::Done);
    // Stepping after Done returns ProtocolViolation
    assert!(matches!(
        mach.step(None),
        Err(CoreError::ProtocolViolation(_))
    ));
}

#[test]
fn grant_judge_refuses_cache_and_missing_ancestor_overlap() {
    let tmp = TempDir::new().unwrap();
    let parent = tmp.path().join("workspace");
    let nested_cache = parent.join("sub").join("cache");
    std::fs::create_dir_all(&parent).unwrap();

    // Writable grant at `parent` covers missing ancestor `parent/sub/cache` -> MUST be refused
    let ctx = GrantJudgeContext {
        explicit_cache_dir: Some(nested_cache.clone()),
        ..GrantJudgeContext::default()
    };
    let grant = HostGrant {
        host_path: parent.clone(),
        guest_path: "/work".to_string(),
        writable: true,
    };
    assert!(matches!(
        judge_host_grants(std::slice::from_ref(&grant), &ctx),
        Err(CoreError::InvalidGrant(_))
    ));

    // Read-only grant at same path is allowed
    let ro_grant = HostGrant {
        writable: false,
        ..grant
    };
    assert!(judge_host_grants(&[ro_grant], &ctx).is_ok());

    // Unrelated sibling writable grant is allowed
    let sibling = tmp.path().join("other");
    std::fs::create_dir_all(&sibling).unwrap();
    let ok_grant = HostGrant {
        host_path: sibling,
        guest_path: "/other".to_string(),
        writable: true,
    };
    assert!(judge_host_grants(&[ok_grant], &ctx).is_ok());
}

#[test]
fn module_cache_rejects_unverified_cwasm_and_loads_verified_roundtrip() {
    let tmp = TempDir::new().unwrap();
    let cache_dir = tmp.path().join("cache");

    let sandbox = SandboxEngine::with_ticker(
        PoolConfig::single_slot(),
        CacheConfig {
            dir: Some(cache_dir.clone()),
            write_blake3_sidecar: true,
            verify_blake3_on_load: true,
            ..CacheConfig::default()
        },
        EpochTicker::manual(),
    )
    .unwrap();

    // Unverified precompiled bytes with mismatched SHA-256 are rejected before touching cache
    let bad = VerifiedCompiledBytes::from_pinned_download(
        b"corrupt native bytes".to_vec(),
        &sha256_hex(b"different"),
        sha256_hex(b"guest"),
        "native".to_string(),
        "bad.cwasm",
    );
    assert!(matches!(bad, Err(CoreError::UnverifiedModule(_))));

    // Compile a real module -> written to guarded cache -> cleared from RAM -> reloaded via deserialize_open_file
    let wasm = wat::parse_str(r#"(module (func (export "_start")))"#).unwrap();
    let (_, digest) = sandbox.load_or_compile_wasm(&wasm, None).unwrap();
    sandbox.module_cache().clear_memory();
    let loaded = sandbox
        .module_cache()
        .try_load_cached(sandbox.engine(), &digest)
        .unwrap();
    assert!(loaded.is_some());

    let report = sandbox.module_cache().verify_cache_integrity().unwrap();
    assert_eq!(report.total_files, 1);
    assert_eq!(report.verified_with_sidecar, 1);
    assert!(report.corrupted.is_empty());
}

#[test]
fn weak_epoch_ticker_does_not_leak_dropped_engines() {
    let ticker = EpochTicker::manual();
    assert_eq!(ticker.registered_count(), 0);
    {
        let _s1 = test_engine(ticker.clone());
        let _s2 = test_engine(ticker.clone());
        assert_eq!(ticker.registered_count(), 2);
        let _arc: Arc<_> = Arc::new(());
    }
    assert_eq!(ticker.registered_count(), 0);
}

#[test]
fn precompile_for_target_supports_portable_host_and_cross_arch() {
    let wasm = wat::parse_str(r#"(module (func (export "_start")))"#).unwrap();
    let pool = PoolConfig::single_slot();

    // Cross-arch target precompiles cleanly without instantiating locally when all-arch is enabled.
    #[cfg(feature = "all-arch")]
    {
        let cross = SandboxEngine::precompile_for_target(&pool, "aarch64-apple-darwin", &wasm)
            .expect("cross-compile aarch64-apple-darwin");
        assert!(!cross.is_empty());
    }

    // Host portable precompiled artifact loads directly through the guarded cache with zero compiles.
    let host_triple = wasiverse_core::host_target_triple().expect("supported host triple");
    let host_cwasm = SandboxEngine::precompile_for_target(&pool, host_triple, &wasm)
        .expect("precompile host portable");
    let cwasm_sha = sha256_hex(&host_cwasm);
    let wasm_sha = sha256_hex(&wasm);

    let tmp = TempDir::new().unwrap();
    let sandbox = SandboxEngine::with_ticker(
        pool,
        CacheConfig {
            dir: Some(tmp.path().join("cache")),
            ..CacheConfig::default()
        },
        EpochTicker::manual(),
    )
    .unwrap();
    let verified = VerifiedCompiledBytes::from_pinned_download(
        host_cwasm,
        &cwasm_sha,
        wasm_sha.clone(),
        "portable".to_string(),
        "test.cwasm",
    )
    .unwrap();
    sandbox
        .module_cache()
        .install_verified_cwasm(&verified)
        .unwrap();
    let before = wasiverse_core::process::process().stats.snapshot();
    let loaded = sandbox
        .module_cache()
        .try_load_cached(sandbox.engine(), &wasm_sha)
        .unwrap();
    assert!(loaded.is_some());
    let after = wasiverse_core::process::process().stats.snapshot();
    assert_eq!(after.compiled, before.compiled);
    assert!(after.loaded > before.loaded);
}

#[test]
fn validate_imports_rejects_global_table_and_tag_imports() {
    let sandbox = test_engine(EpochTicker::manual());
    let cases = [
        r#"(module (import "wasi_snapshot_preview1" "g" (global i32)) (func (export "_start")))"#,
        r#"(module (import "wasi_snapshot_preview1" "t" (table 1 funcref)) (func (export "_start")))"#,
        r#"(module (import "wasi_snapshot_preview1" "e" (tag (param i32))) (func (export "_start")))"#,
    ];
    for wat_src in cases {
        let wasm = wat::parse_str(wat_src).unwrap();
        assert!(
            matches!(
                sandbox.run_wasm(&wasm, RunConfig::default(), |seq, _| HostReply::Slept {
                    seq
                }),
                Err(CoreError::DisallowedImport { .. })
            ),
            "expected DisallowedImport for {wat_src}"
        );
    }
}

#[test]
fn pool_exhaustion_returns_error_and_recovers_on_drop() {
    let sandbox = test_engine(EpochTicker::manual());
    let busy_wat = r#"
    (module
      (func (export "_start")
        (local $i i32)
        (loop $l
          (local.set $i (i32.add (local.get $i) (i32.const 1)))
          (br_if $l (i32.lt_u (local.get $i) (i32.const 50000))))))
    "#;
    let wasm = wat::parse_str(busy_wat).unwrap();
    let (module, _) = sandbox.load_or_compile_wasm(&wasm, None).unwrap();
    let pre = sandbox.prepare_module(&module, false).unwrap();

    // First run occupies the single pool slot and yields mid-execution with non-zero monotonic fuel.
    let mut m1 = sandbox
        .start_step_machine(
            pre.clone(),
            RunConfig {
                entrypoint: Entrypoint::Command,
                fuel_slice: 1_000,
                ..RunConfig::default()
            },
        )
        .unwrap();
    let s1 = m1.step(None).unwrap();
    let f1 = match s1 {
        Step::Yielded { fuel_used } => fuel_used,
        other => panic!("expected first Step::Yielded, got {other:?}"),
    };
    assert!(f1 > 0, "Step::Yielded must report non-zero fuel_used");

    let s2 = m1.step(None).unwrap();
    let f2 = match s2 {
        Step::Yielded { fuel_used } => fuel_used,
        other => panic!("expected second Step::Yielded, got {other:?}"),
    };
    assert!(
        f2 > f1,
        "fuel_used must increase monotonically across yields"
    );

    // Second concurrent run on the 1-slot pool must fail cleanly with CoreError::PoolExhausted.
    let mut m2 = sandbox
        .start_step_machine(pre.clone(), RunConfig::default())
        .unwrap();
    let err = m2.step(None).unwrap_err();
    assert!(matches!(err, CoreError::PoolExhausted));

    // Dropping m1 returns the slot so a fresh run succeeds immediately.
    drop(m1);
    verify_slot_reusable(&sandbox);
}

#[test]
fn host_mount_closes_uncommitted_on_trap_and_cancel_preserves_stdout() {
    let sandbox = test_engine(EpochTicker::manual());

    // Guest opens a file on host mount /data (preopen fd 3), writes "hello" to stdout, then loops.
    let open_and_loop_wat = r#"
    (module
      (import "wasi_snapshot_preview1" "path_open"
        (func $open (param i32 i32 i32 i32 i32 i64 i64 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_write"
        (func $write (param i32 i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 16) "out.txt")
      (data (i32.const 32) "hello")
      (func (export "_start")
        ;; path_open(fd=3, dirflags=0, path=16, len=7, oflags=1(creat), rights_base=all, rights_inh=0, fdflags=0, out_fd=64)
        (drop (call $open (i32.const 3) (i32.const 0) (i32.const 16) (i32.const 7) (i32.const 1)
          (i64.const 268435455) (i64.const 0) (i32.const 0) (i32.const 64)))
        ;; fd_write(1, iov@80=[32, 5], 1, nwritten@96)
        (i32.store (i32.const 80) (i32.const 32))
        (i32.store (i32.const 84) (i32.const 5))
        (drop (call $write (i32.const 1) (i32.const 80) (i32.const 1) (i32.const 96)))
        ;; infinite loop until cancelled
        (loop $spin (br $spin))
      )
    )"#;
    let wasm = wat::parse_str(open_and_loop_wat).unwrap();
    let (module, _) = sandbox.load_or_compile_wasm(&wasm, None).unwrap();
    let pre = sandbox.prepare_module(&module, false).unwrap();

    let mut machine = sandbox
        .start_step_machine(
            pre,
            RunConfig {
                entrypoint: Entrypoint::Command,
                fuel_slice: 1_000,
                mounts: vec![MountSpec {
                    guest_path: "/data".to_string(),
                    writable: true,
                    backend: MountBackend::Host { mount_id: 7 },
                }],
                ..RunConfig::default()
            },
        )
        .unwrap();

    let cancel = machine.cancel_handle();
    let mut reply: Option<HostReply> = None;
    let mut close_commits = Vec::new();
    let mut saw_yield_after_open = false;

    let out = loop {
        match machine.step(reply.take()).unwrap() {
            Step::NeedsHost {
                seq,
                request: HostRequest::Fs(fs_req),
                fuel_used,
                ..
            } => match fs_req {
                FsRequest::Open { .. } => {
                    assert!(
                        fuel_used > 0,
                        "NeedsHost must report exact non-zero fuel_used"
                    );
                    let stat = FileStat {
                        dev: 0,
                        ino: 99,
                        file_type: FileType::RegularFile,
                        nlink: 1,
                        size: 0,
                        atim_ns: 0,
                        mtim_ns: 0,
                        ctim_ns: 0,
                    };
                    reply = Some(HostReply::Fs {
                        seq,
                        result: Ok(FsReply::Opened(OpenedHandle { handle: 42, stat })),
                    });
                }
                FsRequest::Close { handle, commit, .. } => {
                    assert_eq!(handle, 42);
                    close_commits.push(commit);
                    reply = Some(HostReply::Fs {
                        seq,
                        result: Ok(FsReply::Unit),
                    });
                }
                _ => {
                    reply = Some(HostReply::Fs {
                        seq,
                        result: Err(FsError::errno(wasiverse_core::wasi_p1::Errno::NoSys)),
                    });
                }
            },
            Step::NeedsHost { seq, .. } => {
                reply = Some(HostReply::Slept { seq });
            }
            Step::Yielded { .. } => {
                if !saw_yield_after_open {
                    saw_yield_after_open = true;
                    cancel.cancel();
                }
            }
            Step::Done(out) => break out,
        }
    };

    assert_eq!(out.termination, Termination::Cancelled);
    assert_eq!(
        out.stdout, b"hello",
        "stdout written before cancel must be preserved"
    );
    assert_eq!(
        close_commits,
        vec![false],
        "open host handle must be closed with commit = false on cancellation"
    );
    verify_slot_reusable(&sandbox);
}

#[test]
fn grant_judge_refuses_parent_above_active_snapshot_and_default_cache() {
    let tmp = TempDir::new().unwrap();
    let parent_dir = tmp.path().join("workspace");
    let snap_dir = parent_dir.join("snaps");
    std::fs::create_dir_all(&snap_dir).unwrap();

    // Register active snapshot dir inside parent_dir; writable grant on parent_dir MUST be refused.
    let _snap_guard = check_snapshot_dir_against_writable_grants(&snap_dir).unwrap();
    let grant_above = HostGrant {
        host_path: parent_dir.clone(),
        guest_path: "/work".to_string(),
        writable: true,
    };
    let ctx = GrantJudgeContext::default();
    assert!(matches!(
        judge_host_grants(std::slice::from_ref(&grant_above), &ctx),
        Err(CoreError::InvalidGrant(_))
    ));

    // When explicit_cache_dir is None, granting the user's default cache directory must still be refused.
    if let Some(default_cache) = wasiverse_core::platform::default_cache_dir()
        && let Some(existing_parent) = default_cache.ancestors().find(|p| p.is_dir())
    {
        let grant_default = HostGrant {
            host_path: existing_parent.to_path_buf(),
            guest_path: "/cache_parent".to_string(),
            writable: true,
        };
        assert!(matches!(
            judge_host_grants(std::slice::from_ref(&grant_default), &ctx),
            Err(CoreError::InvalidGrant(_))
        ));
    }
}

#[test]
fn session_handles_void_shutdown_null_host_alloc_and_trapped_quit_shutdown() {
    let sandbox = SandboxEngine::with_ticker(
        PoolConfig::on_demand(),
        CacheConfig {
            dir: None,
            ..CacheConfig::default()
        },
        EpochTicker::manual(),
    )
    .unwrap();

    // Reactor with `shutdown: () -> ()` (void) that traps on shutdown, `host_alloc` returning 0
    // (must NOT overwrite address 0), and `turn` returning 256 + 7 (quit with exit code 7).
    let reactor_wat = r#"
    (module
      (memory (export "memory") 1)
      (data (i32.const 0) "\aa\bb\cc\dd")
      (func (export "host_alloc") (param i32) (result i32)
        (i32.const 0))
      (func (export "turn") (param $ptr i32) (param $len i32) (result i32)
        ;; Verify address 0 was NOT overwritten when host_alloc returned 0
        (if (i32.ne (i32.load (i32.const 0)) (i32.const 0xddccbbaa))
          (then (unreachable)))
        (i32.const 263))
      (func (export "shutdown")
        (unreachable))
    )"#;
    let wasm = wat::parse_str(reactor_wat).unwrap();
    let (module, _) = sandbox.load_or_compile_wasm(&wasm, None).unwrap();
    let pre = sandbox.prepare_module(&module, false).unwrap();

    // Must open cleanly without panicking on `shutdown: () -> ()`.
    let mut sess = sandbox
        .open_session(pre, SessionConfig::default(), |seq, _| HostReply::Slept {
            seq,
        })
        .expect("open session with void shutdown");

    let out = sess
        .run_turn(
            TurnConfig {
                code: b"print(1)".to_vec(),
                stdin: Vec::new(),
                fuel_limit: None,
                fuel_slice: 10_000,
                deadline: None,
                output: OutputConfig::default(),
            },
            |seq, _| HostReply::Slept { seq },
        )
        .expect("run quit turn");
    assert_eq!(out.termination, Termination::Exited(7));
    assert!(out.ended_session);
    assert_eq!(sess.ended(), Some("quit"));
    assert!(matches!(
        sess.shutdown_outcome(),
        Some(ShutdownOutcome::Trapped(_))
    ));
}
