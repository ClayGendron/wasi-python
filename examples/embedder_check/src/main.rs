#![forbid(unsafe_code)]
//! Generic embedder verification binary proving single-Wasmtime dual-engine embedding with
//! `default-features = false` (no `os-fs`, no `download`, no Tokio), shared `EpochTicker` with
//! weak RAII engine unregistration, concurrent dual-engine execution without pool deadlock,
//! instant drop-on-cancel, and WASI-boundary deterministic replay.

use std::sync::Arc;
use wasiverse_core::SandboxEngine;
use wasiverse_core::cache::CacheConfig;
use wasiverse_core::config::{Entrypoint, PoolConfig, RunConfig};
use wasiverse_core::epoch::EpochTicker;
use wasiverse_core::error::Termination;
use wasiverse_core::step::{HostReply, HostRequest, Step};
use wasiverse_core::wasi_p1::DeterminismConfig;
use wasiverse_core::wasmtime::{Config as WtConfig, Engine, Module, Store};

const HELPER_MODULE_WAT: &str = r#"
(module
  (func (export "add") (param i32 i32) (result i32)
    (i32.add (local.get 0) (local.get 1)))
)
"#;

const DETERMINISTIC_GUEST_WAT: &str = r#"
(module
  (import "wasi_snapshot_preview1" "random_get" (func $rand (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "clock_time_get" (func $clock (param i32 i64 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_write" (func $write (param i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (func (export "_start")
    (drop (call $rand (i32.const 104) (i32.const 16)))
    (drop (call $clock (i32.const 0) (i64.const 1) (i32.const 120)))
    (i32.store (i32.const 0) (i32.const 104))
    (i32.store (i32.const 4) (i32.const 24))
    (drop (call $write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 16)))
  )
)
"#;

const SUSPENDING_GUEST_WAT: &str = r#"
(module
  (import "wasiverse_host" "call" (func $door (param i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (func (export "host_alloc") (param i32) (result i32) (i32.const 2048))
  (func (export "_start")
    (drop (call $door (i32.const 0) (i32.const 4) (i32.const 64) (i32.const 68)))
    (drop (call $door (i32.const 0) (i32.const 4) (i32.const 64) (i32.const 68)))
  )
)
"#;

fn run_embedder_check() {
    let ticker = EpochTicker::manual();

    // 1. Secondary non-pooling engine sharing the exact same re-exported wasmtime & EpochTicker.
    let mut helper_cfg = WtConfig::new();
    helper_cfg.epoch_interruption(true);
    helper_cfg.macos_use_mach_ports(false);
    let helper_engine = Arc::new(Engine::new(&helper_cfg).expect("helper engine"));
    let helper_reg = ticker.register(Arc::clone(&helper_engine));
    assert_eq!(ticker.registered_count(), 1);

    // 2. Primary pooling SandboxEngine sharing the same ticker.
    {
        let sandbox = SandboxEngine::with_ticker(
            PoolConfig::single_slot(),
            CacheConfig {
                dir: None,
                ..CacheConfig::default()
            },
            ticker.clone(),
        )
        .expect("sandbox engine");
        assert_eq!(ticker.registered_count(), 2);

        // Concurrent dual-engine check: run helper module while a guest StepMachine is suspended
        // occupying the single pooling slot (must never deadlock).
        let sus_wasm = wat::parse_str(SUSPENDING_GUEST_WAT).unwrap();
        let (sus_mod, _) = sandbox.load_or_compile_wasm(&sus_wasm, None).unwrap();
        let sus_pre = sandbox.prepare_module(&sus_mod, true).unwrap();
        let mut machine = sandbox
            .start_step_machine(
                sus_pre,
                RunConfig {
                    entrypoint: Entrypoint::Command,
                    host_door_enabled: true,
                    ..RunConfig::default()
                },
            )
            .unwrap();

        let step = machine.step(None).unwrap();
        assert!(matches!(
            step,
            Step::NeedsHost {
                request: HostRequest::ToolCall { .. },
                ..
            }
        ));

        // Execute helper module on secondary engine while sandbox pool slot is occupied.
        let helper_mod =
            Module::new(&helper_engine, wat::parse_str(HELPER_MODULE_WAT).unwrap()).unwrap();
        let mut helper_store = Store::new(&helper_engine, ());
        helper_store.set_epoch_deadline(10);
        let helper_inst =
            wasiverse_core::wasmtime::Instance::new(&mut helper_store, &helper_mod, &[]).unwrap();
        let add = helper_inst
            .get_typed_func::<(i32, i32), i32>(&mut helper_store, "add")
            .unwrap();
        assert_eq!(add.call(&mut helper_store, (19, 23)).unwrap(), 42);

        // Drop suspended machine mid-call; slot must immediately return to the 1-slot pool.
        drop(machine);

        // 3. Deterministic replay check: two fresh runs with identical seed produce identical bytes.
        let det_wasm = wat::parse_str(DETERMINISTIC_GUEST_WAT).unwrap();
        let seed = [0x42u8; 32];
        let run_once = || {
            sandbox
                .run_wasm(
                    &det_wasm,
                    RunConfig {
                        entrypoint: Entrypoint::Command,
                        determinism: DeterminismConfig::deterministic(seed),
                        ..RunConfig::default()
                    },
                    |seq, _| HostReply::Slept { seq },
                )
                .unwrap()
        };
        let r1 = run_once();
        let r2 = run_once();
        assert_eq!(r1.termination, Termination::Exited(0));
        assert_eq!(r2.termination, Termination::Exited(0));
        assert_eq!(r1.stdout.len(), 24);
        assert_eq!(r1.stdout, r2.stdout);
        assert_eq!(r1.fuel_used, r2.fuel_used);
        assert!(r1.fuel_used.unwrap() > 0);
    }

    // 4. Verify weak RAII unregistration cleaned up the dropped SandboxEngine.
    assert_eq!(ticker.registered_count(), 1);
    drop(helper_reg);
    drop(helper_engine);
    assert_eq!(ticker.registered_count(), 0);
}

fn main() {
    run_embedder_check();
    println!("embedder_check: ok");
}

#[cfg(test)]
mod tests {
    use super::run_embedder_check;

    #[test]
    fn embedder_dual_engine_and_replay_check() {
        run_embedder_check();
    }
}
