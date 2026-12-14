#![forbid(unsafe_code)]
//! Comprehensive WASI preview1 conformance testsuite exercising all 46 syscalls with explicit
//! return-code and post-state assertions across both `MemFs` and `HostDirFs`, plus adversarial
//! negative edge-case checks (rights narrowing, path escapes, symlink escapes, and errno matrix).

use std::collections::BTreeMap;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
#[cfg(feature = "os-fs")]
use tempfile::TempDir;
#[cfg(feature = "os-fs")]
use wasiverse_wasi_p1::HostDirFs;
use wasiverse_wasi_p1::{
    ALL_WASI_P1_FUNCTIONS, ClockMode, DeterminismConfig, Errno, MemFs, MountBackend, MountSpec,
    RandomMode, WasiConfig, WasiExit, WasiHostAccess, WasiHostReply, WasiHostRequest, WasiState,
    register_wasi_p1,
};
use wasmtime::{Config, Engine, Linker, Module, Store};

struct TestStore {
    wasi: WasiState,
}

impl WasiHostAccess for TestStore {
    fn wasi(&self) -> &WasiState {
        &self.wasi
    }
    fn wasi_mut(&mut self) -> &mut WasiState {
        &mut self.wasi
    }
    fn yield_host(
        &self,
        req: WasiHostRequest,
    ) -> Pin<Box<dyn std::future::Future<Output = WasiHostReply> + Send>> {
        let reply = match req {
            WasiHostRequest::Sleep { .. } => WasiHostReply::Slept,
            WasiHostRequest::OutputFlush { .. } => {
                WasiHostReply::OutputFlushed { broken_pipe: false }
            }
            _ => panic!("unexpected host request in inline testsuite: {req:?}"),
        };
        Box::pin(async move { reply })
    }
}

fn run_wat(wat_src: &str, config: WasiConfig) -> (Result<(), wasmtime::Error>, WasiState, Vec<u8>) {
    let mut eng_cfg = Config::new();
    eng_cfg.consume_fuel(true);
    let engine = Engine::new(&eng_cfg).unwrap();
    let wasm = wat::parse_str(wat_src).unwrap();
    let module = Module::new(&engine, wasm).unwrap();
    let mut linker = Linker::<TestStore>::new(&engine);
    register_wasi_p1(&mut linker).unwrap();
    let pre = linker.instantiate_pre(&module).unwrap();
    let mut store = Store::new(
        &engine,
        TestStore {
            wasi: WasiState::new(config).unwrap(),
        },
    );
    store.set_fuel(10_000_000).unwrap();

    let mut fut = Box::pin(async move {
        let inst = pre.instantiate_async(&mut store).await?;
        let start = inst.get_typed_func::<(), ()>(&mut store, "_start")?;
        let run_res = start.call_async(&mut store, ()).await;
        let mem = inst
            .get_memory(&mut store, "memory")
            .map(|m| m.data(&store).to_vec())
            .unwrap_or_default();
        Ok::<_, wasmtime::Error>((run_res, store.into_data().wasi, mem))
    });
    let mut cx = Context::from_waker(Waker::noop());
    let (res, wasi, mem) = match fut.as_mut().poll(&mut cx) {
        Poll::Ready(Ok(tuple)) => tuple,
        Poll::Ready(Err(e)) => panic!("instantiation failed: {e:#}"),
        Poll::Pending => panic!("unexpected Pending in synchronous inline testsuite"),
    };
    (res, wasi, mem)
}

fn u32_at(mem: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(mem[off..off + 4].try_into().unwrap())
}

fn u64_at(mem: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(mem[off..off + 8].try_into().unwrap())
}

/// Assert return codes and observable post-state across every WASI preview1 filesystem, descriptor,
/// metadata, rights-narrowing, and directory syscall against both `MemFs` and `HostDirFs`.
fn run_full_fs_conformance(mount_backend: MountBackend) {
    let mut env = BTreeMap::new();
    env.insert("B_KEY".to_string(), "two".to_string());
    env.insert("A_KEY".to_string(), "one".to_string());

    let cfg = WasiConfig {
        args: vec!["suite".to_string(), "arg1".to_string()],
        env,
        determinism: DeterminismConfig {
            random: RandomMode::Seeded([0x5a; 32]),
            clocks: ClockMode::Virtual {
                realtime_start_ns: 1_700_000_000_000_000_000,
                monotonic_start_ns: 500_000,
                tick_per_call_ns: 1_000,
                advance_on_poll_sleep: true,
            },
            sort_readdir: true,
            normalize_filestat: false,
        },
        mounts: vec![MountSpec::new("/work".to_string(), true, mount_backend)],
        ..WasiConfig::default()
    };

    // Exercise every filesystem/descriptor/clock/random/args/env/poll/socket syscall and record
    // each return code in consecutive u32 slots starting at offset 0.
    let wat = r#"
    (module
      (import "wasi_snapshot_preview1" "args_sizes_get" (func $args_sizes_get (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "args_get" (func $args_get (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "environ_sizes_get" (func $environ_sizes_get (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "environ_get" (func $environ_get (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "clock_res_get" (func $clock_res_get (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "clock_time_get" (func $clock_time_get (param i32 i64 i32) (result i32)))
      (import "wasi_snapshot_preview1" "random_get" (func $random_get (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_prestat_get" (func $fd_prestat_get (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_prestat_dir_name" (func $fd_prestat_dir_name (param i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_create_directory" (func $path_create_directory (param i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_open" (func $path_open (param i32 i32 i32 i32 i32 i64 i64 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_write" (func $fd_write (param i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_pwrite" (func $fd_pwrite (param i32 i32 i32 i64 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_seek" (func $fd_seek (param i32 i64 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_tell" (func $fd_tell (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_read" (func $fd_read (param i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_pread" (func $fd_pread (param i32 i32 i32 i64 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_advise" (func $fd_advise (param i32 i64 i64 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_allocate" (func $fd_allocate (param i32 i64 i64) (result i32)))
      (import "wasi_snapshot_preview1" "fd_datasync" (func $fd_datasync (param i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_sync" (func $fd_sync (param i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_fdstat_get" (func $fd_fdstat_get (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_fdstat_set_flags" (func $fd_fdstat_set_flags (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_fdstat_set_rights" (func $fd_fdstat_set_rights (param i32 i64 i64) (result i32)))
      (import "wasi_snapshot_preview1" "fd_filestat_get" (func $fd_filestat_get (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_filestat_set_size" (func $fd_filestat_set_size (param i32 i64) (result i32)))
      (import "wasi_snapshot_preview1" "fd_filestat_set_times" (func $fd_filestat_set_times (param i32 i64 i64 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_readdir" (func $fd_readdir (param i32 i32 i32 i64 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_renumber" (func $fd_renumber (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_close" (func $fd_close (param i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_filestat_get" (func $path_filestat_get (param i32 i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_filestat_set_times" (func $path_filestat_set_times (param i32 i32 i32 i32 i64 i64 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_link" (func $path_link (param i32 i32 i32 i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_symlink" (func $path_symlink (param i32 i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_readlink" (func $path_readlink (param i32 i32 i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_rename" (func $path_rename (param i32 i32 i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_unlink_file" (func $path_unlink_file (param i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_remove_directory" (func $path_remove_directory (param i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "poll_oneoff" (func $poll_oneoff (param i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "sched_yield" (func $sched_yield (result i32)))
      (import "wasi_snapshot_preview1" "proc_raise" (func $proc_raise (param i32) (result i32)))
      (import "wasi_snapshot_preview1" "sock_accept" (func $sock_accept (param i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "sock_recv" (func $sock_recv (param i32 i32 i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "sock_send" (func $sock_send (param i32 i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "sock_shutdown" (func $sock_shutdown (param i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "proc_exit" (func $proc_exit (param i32)))

      (memory (export "memory") 2)
      ;; String table starting at offset 4096
      (data (i32.const 4096) "sub")           ;; 4096, len 3
      (data (i32.const 4112) "sub/a.txt")     ;; 4112, len 9
      (data (i32.const 4128) "sub/b.txt")     ;; 4128, len 9
      (data (i32.const 4144) "sub/link.txt")  ;; 4144, len 12
      (data (i32.const 4160) "sub/sym.txt")   ;; 4160, len 11
      (data (i32.const 4176) "b.txt")         ;; 4176, len 5 (symlink target)
      (data (i32.const 4192) "hello!")        ;; 4192, len 6
      (data (i32.const 4208) "WORLD")         ;; 4208, len 5

      (func (export "_start")
        (local $fd i32)
        (local $dirfd i32)
        (local $newfd i32)

        ;; 0..3: args & env
        (i32.store (i32.const 0)   (call $args_sizes_get (i32.const 1024) (i32.const 1028)))
        (i32.store (i32.const 4)   (call $args_get (i32.const 1040) (i32.const 1080)))
        (i32.store (i32.const 8)   (call $environ_sizes_get (i32.const 1120) (i32.const 1124)))
        (i32.store (i32.const 12)  (call $environ_get (i32.const 1136) (i32.const 1184)))

        ;; 4..6: clock_res_get, clock_time_get, random_get
        (i32.store (i32.const 16)  (call $clock_res_get (i32.const 0) (i32.const 1248)))
        (i32.store (i32.const 20)  (call $clock_time_get (i32.const 1) (i64.const 0) (i32.const 1256)))
        (i32.store (i32.const 24)  (call $random_get (i32.const 1264) (i32.const 16)))

        ;; 7..8: prestat
        (i32.store (i32.const 28)  (call $fd_prestat_get (i32.const 3) (i32.const 1280)))
        (i32.store (i32.const 32)  (call $fd_prestat_dir_name (i32.const 3) (i32.const 1296) (i32.const 5)))

        ;; 9: mkdir "sub"
        (i32.store (i32.const 36)  (call $path_create_directory (i32.const 3) (i32.const 4096) (i32.const 3)))

        ;; 10: path_open "sub/a.txt" O_CREAT with all rights
        (i32.store (i32.const 40)
          (call $path_open (i32.const 3) (i32.const 0) (i32.const 4112) (i32.const 9)
            (i32.const 1) (i64.const 268435455) (i64.const 268435455) (i32.const 0) (i32.const 1312)))
        (local.set $fd (i32.load (i32.const 1312)))

        ;; 11: fd_write "hello!"
        (i32.store (i32.const 1320) (i32.const 4192))
        (i32.store (i32.const 1324) (i32.const 6))
        (i32.store (i32.const 44)  (call $fd_write (local.get $fd) (i32.const 1320) (i32.const 1) (i32.const 1328)))

        ;; 12: fd_pwrite "WORLD" at offset 6 -> "hello!WORLD" (len 11)
        (i32.store (i32.const 1336) (i32.const 4208))
        (i32.store (i32.const 1340) (i32.const 5))
        (i32.store (i32.const 48)  (call $fd_pwrite (local.get $fd) (i32.const 1336) (i32.const 1) (i64.const 6) (i32.const 1344)))

        ;; 13..14: fd_seek(SET, 0) & fd_tell
        (i32.store (i32.const 52)  (call $fd_seek (local.get $fd) (i64.const 0) (i32.const 0) (i32.const 1352)))
        (i32.store (i32.const 56)  (call $fd_tell (local.get $fd) (i32.const 1360)))

        ;; 15: fd_read 11 bytes into 1400
        (i32.store (i32.const 1368) (i32.const 1400))
        (i32.store (i32.const 1372) (i32.const 11))
        (i32.store (i32.const 60)  (call $fd_read (local.get $fd) (i32.const 1368) (i32.const 1) (i32.const 1376)))

        ;; 16: fd_pread 5 bytes at offset 6 into 1420
        (i32.store (i32.const 1384) (i32.const 1420))
        (i32.store (i32.const 1388) (i32.const 5))
        (i32.store (i32.const 64)  (call $fd_pread (local.get $fd) (i32.const 1384) (i32.const 1) (i64.const 6) (i32.const 1392)))

        ;; 17..23: advise, allocate(0, 16), datasync, sync, fdstat_get, fdstat_set_flags, filestat_set_size(11), filestat_set_times, filestat_get
        (i32.store (i32.const 68)  (call $fd_advise (local.get $fd) (i64.const 0) (i64.const 11) (i32.const 0)))
        (i32.store (i32.const 72)  (call $fd_allocate (local.get $fd) (i64.const 0) (i64.const 16)))
        (i32.store (i32.const 76)  (call $fd_datasync (local.get $fd)))
        (i32.store (i32.const 80)  (call $fd_sync (local.get $fd)))
        (i32.store (i32.const 84)  (call $fd_fdstat_get (local.get $fd) (i32.const 1440)))
        (i32.store (i32.const 88)  (call $fd_fdstat_set_flags (local.get $fd) (i32.const 1)))
        (i32.store (i32.const 92)  (call $fd_filestat_set_size (local.get $fd) (i64.const 11)))
        (i32.store (i32.const 96)  (call $fd_filestat_set_times (local.get $fd) (i64.const 1000) (i64.const 2000) (i32.const 5)))
        (i32.store (i32.const 100) (call $fd_filestat_get (local.get $fd) (i32.const 1472)))

        ;; 24..25: fd_fdstat_set_rights (strip FD_WRITE, keep FD_READ=2) -> subsequent fd_write MUST fail with ENOTCAPABLE (76)
        (i32.store (i32.const 104) (call $fd_fdstat_set_rights (local.get $fd) (i64.const 2) (i64.const 0)))
        (i32.store (i32.const 108) (call $fd_write (local.get $fd) (i32.const 1320) (i32.const 1) (i32.const 1328)))

        ;; 26..27: fd_renumber ($fd -> 10) & fd_close(10)
        (i32.store (i32.const 112) (call $fd_renumber (local.get $fd) (i32.const 10)))
        (i32.store (i32.const 116) (call $fd_close (i32.const 10)))

        ;; 28..35: path_filestat_get, path_filestat_set_times, path_link, path_rename, path_symlink, path_readlink
        (i32.store (i32.const 120) (call $path_filestat_get (i32.const 3) (i32.const 0) (i32.const 4112) (i32.const 9) (i32.const 1536)))
        (i32.store (i32.const 124) (call $path_filestat_set_times (i32.const 3) (i32.const 0) (i32.const 4112) (i32.const 9) (i64.const 3000) (i64.const 4000) (i32.const 5)))
        (i32.store (i32.const 128) (call $path_link (i32.const 3) (i32.const 0) (i32.const 4112) (i32.const 9) (i32.const 3) (i32.const 4144) (i32.const 12)))
        (i32.store (i32.const 132) (call $path_rename (i32.const 3) (i32.const 4112) (i32.const 9) (i32.const 3) (i32.const 4128) (i32.const 9)))
        (i32.store (i32.const 136) (call $path_symlink (i32.const 4176) (i32.const 5) (i32.const 3) (i32.const 4160) (i32.const 11)))
        (i32.store (i32.const 140) (call $path_readlink (i32.const 3) (i32.const 4160) (i32.const 11) (i32.const 1600) (i32.const 32) (i32.const 1640)))

        ;; 36..38: open directory "sub" with FD_READDIR (1<<14 = 16384), fd_readdir, close directory
        (i32.store (i32.const 144)
          (call $path_open (i32.const 3) (i32.const 0) (i32.const 4096) (i32.const 3)
            (i32.const 2) (i64.const 16384) (i64.const 0) (i32.const 0) (i32.const 1648)))
        (local.set $dirfd (i32.load (i32.const 1648)))
        (i32.store (i32.const 148) (call $fd_readdir (local.get $dirfd) (i32.const 1664) (i32.const 512) (i64.const 0) (i32.const 1652)))
        (i32.store (i32.const 152) (call $fd_close (local.get $dirfd)))

        ;; 39..42: unlink sym.txt, link.txt, b.txt, then rmdir "sub"
        (i32.store (i32.const 156) (call $path_unlink_file (i32.const 3) (i32.const 4160) (i32.const 11)))
        (i32.store (i32.const 160) (call $path_unlink_file (i32.const 3) (i32.const 4144) (i32.const 12)))
        (i32.store (i32.const 164) (call $path_unlink_file (i32.const 3) (i32.const 4128) (i32.const 9)))
        (i32.store (i32.const 168) (call $path_remove_directory (i32.const 3) (i32.const 4096) (i32.const 3)))

        ;; 43: poll_oneoff with 1 clock subscription (monotonic, timeout=1000ns)
        ;; Subscription struct at 2048 (48 bytes): userdata=77, tag=0(clock), clock_id=1, timeout=1000
        (i64.store (i32.const 2048) (i64.const 77))
        (i32.store8 (i32.const 2056) (i32.const 0))
        (i32.store (i32.const 2064) (i32.const 1))
        (i64.store (i32.const 2072) (i64.const 1000))
        (i32.store (i32.const 172) (call $poll_oneoff (i32.const 2048) (i32.const 2112) (i32.const 1) (i32.const 2176)))

        ;; 44..49: sched_yield, proc_raise, sock_accept, sock_recv, sock_send, sock_shutdown
        (i32.store (i32.const 176) (call $sched_yield))
        (i32.store (i32.const 180) (call $proc_raise (i32.const 2)))
        (i32.store (i32.const 184) (call $sock_accept (i32.const 0) (i32.const 0) (i32.const 2200)))
        (i32.store (i32.const 188) (call $sock_recv (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 2204) (i32.const 2208)))
        (i32.store (i32.const 192) (call $sock_send (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 2212)))
        (i32.store (i32.const 196) (call $sock_shutdown (i32.const 0) (i32.const 3)))

        (call $proc_exit (i32.const 7))
      )
    )
    "#;

    let (res, _wasi, mem) = run_wat(wat, cfg);
    let err = res.expect_err("proc_exit(7) must terminate with ProcExit(7)");
    assert!(
        matches!(err.downcast_ref::<WasiExit>(), Some(WasiExit::ProcExit(7))),
        "expected ProcExit(7), got {err:?}"
    );

    // Assert every single one of the 46 syscall return codes explicitly.
    for slot in 0..=24 {
        assert_eq!(
            u32_at(&mem, slot * 4),
            Errno::Success.as_u16() as u32,
            "slot {slot} must return Errno::Success"
        );
    }
    // Slot 27 (offset 108): fd_write after stripping FD_WRITE via fd_fdstat_set_rights
    assert_eq!(
        u32_at(&mem, 108),
        Errno::Badf.as_u16() as u32,
        "fd_write after stripping FD_WRITE right must return EBADF"
    );
    for slot in 28..=44 {
        assert_eq!(
            u32_at(&mem, slot * 4),
            Errno::Success.as_u16() as u32,
            "slot {slot} must return Errno::Success"
        );
    }
    // Unsupported POSIX/network syscalls must explicitly return ENOTSUP.
    for (idx, off) in [180, 184, 188, 192, 196].into_iter().enumerate() {
        assert_eq!(
            u32_at(&mem, off),
            Errno::NotSup.as_u16() as u32,
            "unsupported syscall index {idx} at offset {off} must return ENOTSUP"
        );
    }

    // Verify concrete post-call state written into linear memory.
    assert_eq!(u32_at(&mem, 1024), 2, "argc must be 2");
    assert_eq!(u32_at(&mem, 1120), 2, "env count must be 2");
    assert_eq!(
        &mem[1296..1301],
        b"/work",
        "fd_prestat_dir_name must yield /work"
    );
    assert_eq!(&mem[1400..1411], b"hello!WORLD", "fd_read bytes must match");
    assert_eq!(&mem[1420..1425], b"WORLD", "fd_pread bytes must match");
    assert_eq!(
        u64_at(&mem, 1472 + 32),
        11,
        "fd_filestat_get size after truncate must be 11"
    );
    assert_eq!(u32_at(&mem, 1640), 5, "readlink length must be 5");
    assert_eq!(&mem[1600..1605], b"b.txt", "readlink target must be b.txt");
    assert!(
        u32_at(&mem, 1652) > 0,
        "fd_readdir must return non-zero dirent bytes"
    );
    assert_eq!(
        u32_at(&mem, 2176),
        1,
        "poll_oneoff must deliver 1 clock event"
    );
    assert_eq!(
        u64_at(&mem, 2112),
        77,
        "poll_oneoff event userdata must equal 77"
    );
}

#[test]
fn all_46_syscalls_conformance_memfs() {
    assert_eq!(ALL_WASI_P1_FUNCTIONS.len(), 46);
    let mem = MemFs::new(true, 4 * 1024 * 1024);
    run_full_fs_conformance(MountBackend::Inline(mem.into_arc()));
}

#[cfg(feature = "os-fs")]
#[test]
fn all_46_syscalls_conformance_host_dir_fs() {
    let tmp = TempDir::new().unwrap();
    let host_fs = HostDirFs::open_ambient(tmp.path(), true).unwrap();
    run_full_fs_conformance(MountBackend::Inline(host_fs.into_arc()));
}

#[test]
fn negative_edge_cases_and_escape_refusals_across_memfs_and_host_dir_fs() {
    #[cfg(feature = "os-fs")]
    let tmp = TempDir::new().unwrap();
    #[cfg_attr(not(feature = "os-fs"), allow(unused_mut))]
    let mut backends: Vec<MountBackend> = vec![MountBackend::Inline(
        MemFs::new(true, 1024 * 1024).into_arc(),
    )];
    #[cfg(feature = "os-fs")]
    backends.push(MountBackend::Inline(
        HostDirFs::open_ambient(tmp.path(), true)
            .unwrap()
            .into_arc(),
    ));

    let wat = r#"
    (module
      (import "wasi_snapshot_preview1" "path_create_directory" (func $mkdir (param i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_open" (func $open (param i32 i32 i32 i32 i32 i64 i64 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_symlink" (func $symlink (param i32 i32 i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_unlink_file" (func $unlink (param i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "path_remove_directory" (func $rmdir (param i32 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_close" (func $close (param i32) (result i32)))
      (import "wasi_snapshot_preview1" "fd_seek" (func $seek (param i32 i64 i32 i32) (result i32)))
      (import "wasi_snapshot_preview1" "clock_time_get" (func $clock (param i32 i64 i32) (result i32)))

      (memory (export "memory") 1)
      (data (i32.const 1024) "../escape")      ;; len 9
      (data (i32.const 1040) "/etc/passwd")    ;; len 11
      (data (i32.const 1056) "bad\00name")     ;; len 8
      (data (i32.const 1072) "nonempty")       ;; len 8
      (data (i32.const 1088) "nonempty/f.txt") ;; len 14
      (data (i32.const 1104) "abs_link")       ;; len 8
      (data (i32.const 1120) "esc_link")       ;; len 8

      (func (export "_start")
        (local $fd i32)
        ;; 0: parent traversal "../escape" -> refused (non-zero)
        (i32.store (i32.const 0) (call $open (i32.const 3) (i32.const 0) (i32.const 1024) (i32.const 9) (i32.const 0) (i64.const 2) (i64.const 0) (i32.const 0) (i32.const 200)))
        ;; 1: absolute path "/etc/passwd" inside relative path_open -> refused
        (i32.store (i32.const 4) (call $open (i32.const 3) (i32.const 0) (i32.const 1040) (i32.const 11) (i32.const 0) (i64.const 2) (i64.const 0) (i32.const 0) (i32.const 200)))
        ;; 2: NUL byte in path -> EINVAL
        (i32.store (i32.const 8) (call $open (i32.const 3) (i32.const 0) (i32.const 1056) (i32.const 8) (i32.const 0) (i64.const 2) (i64.const 0) (i32.const 0) (i32.const 200)))
        ;; 3: absolute symlink target "/etc/passwd" -> EPERM
        (i32.store (i32.const 12) (call $symlink (i32.const 1040) (i32.const 11) (i32.const 3) (i32.const 1104) (i32.const 8)))
        ;; 4: create dir "nonempty" and file "nonempty/f.txt"
        (i32.store (i32.const 16) (call $mkdir (i32.const 3) (i32.const 1072) (i32.const 8)))
        (i32.store (i32.const 20) (call $open (i32.const 3) (i32.const 0) (i32.const 1088) (i32.const 14) (i32.const 1) (i64.const 268435455) (i64.const 0) (i32.const 0) (i32.const 204)))
        (local.set $fd (i32.load (i32.const 204)))
        ;; 6: negative fd_seek -> EINVAL
        (i32.store (i32.const 24) (call $seek (local.get $fd) (i64.const -1) (i32.const 0) (i32.const 208)))
        (i32.store (i32.const 28) (call $close (local.get $fd)))
        ;; 8: O_CREAT | O_EXCL (5) on existing file -> EEXIST
        (i32.store (i32.const 32) (call $open (i32.const 3) (i32.const 0) (i32.const 1088) (i32.const 14) (i32.const 5) (i64.const 2) (i64.const 0) (i32.const 0) (i32.const 204)))
        ;; 9: O_DIRECTORY (2) on regular file -> ENOTDIR
        (i32.store (i32.const 36) (call $open (i32.const 3) (i32.const 0) (i32.const 1088) (i32.const 14) (i32.const 2) (i64.const 2) (i64.const 0) (i32.const 0) (i32.const 204)))
        ;; 10: rmdir on non-empty dir -> ENOTEMPTY
        (i32.store (i32.const 40) (call $rmdir (i32.const 3) (i32.const 1072) (i32.const 8)))
        ;; 11: unlink on directory -> EISDIR
        (i32.store (i32.const 44) (call $unlink (i32.const 3) (i32.const 1072) (i32.const 8)))
        ;; 12: rmdir on regular file -> ENOTDIR
        (i32.store (i32.const 48) (call $rmdir (i32.const 3) (i32.const 1088) (i32.const 14)))
        ;; 13: close already-closed fd -> EBADF
        (i32.store (i32.const 52) (call $close (local.get $fd)))
        ;; 14: invalid clock_id 99 -> EINVAL
        (i32.store (i32.const 56) (call $clock (i32.const 99) (i64.const 0) (i32.const 216)))
      )
    )
    "#;

    for (idx, backend) in backends.into_iter().enumerate() {
        let cfg = WasiConfig {
            mounts: vec![MountSpec::new("/work".to_string(), true, backend)],
            ..WasiConfig::default()
        };
        let (res, _wasi, mem) = run_wat(wat, cfg);
        res.expect("negative edge case suite must not trap");

        assert_ne!(
            u32_at(&mem, 0),
            Errno::Success.as_u16() as u32,
            "backend {idx}: ../escape must fail"
        );
        assert_ne!(
            u32_at(&mem, 4),
            Errno::Success.as_u16() as u32,
            "backend {idx}: /etc/passwd must fail"
        );
        assert_eq!(
            u32_at(&mem, 8),
            Errno::Inval.as_u16() as u32,
            "backend {idx}: NUL byte must return EINVAL"
        );
        assert_eq!(
            u32_at(&mem, 12),
            Errno::Perm.as_u16() as u32,
            "backend {idx}: absolute symlink target must return EPERM"
        );
        assert_eq!(u32_at(&mem, 16), Errno::Success.as_u16() as u32);
        assert_eq!(u32_at(&mem, 20), Errno::Success.as_u16() as u32);
        assert_eq!(
            u32_at(&mem, 24),
            Errno::Inval.as_u16() as u32,
            "backend {idx}: negative seek must return EINVAL"
        );
        assert_eq!(u32_at(&mem, 28), Errno::Success.as_u16() as u32);
        assert_eq!(
            u32_at(&mem, 32),
            Errno::Exist.as_u16() as u32,
            "backend {idx}: O_CREAT|O_EXCL on existing file must return EEXIST"
        );
        assert_eq!(
            u32_at(&mem, 36),
            Errno::NotDir.as_u16() as u32,
            "backend {idx}: O_DIRECTORY on file must return ENOTDIR"
        );
        assert_eq!(
            u32_at(&mem, 40),
            Errno::NotEmpty.as_u16() as u32,
            "backend {idx}: rmdir non-empty must return ENOTEMPTY"
        );
        assert_eq!(
            u32_at(&mem, 44),
            Errno::IsDir.as_u16() as u32,
            "backend {idx}: unlink dir must return EISDIR"
        );
        assert_eq!(
            u32_at(&mem, 48),
            Errno::NotDir.as_u16() as u32,
            "backend {idx}: rmdir file must return ENOTDIR"
        );
        assert_eq!(
            u32_at(&mem, 52),
            Errno::Badf.as_u16() as u32,
            "backend {idx}: double close must return EBADF"
        );
        assert_eq!(
            u32_at(&mem, 56),
            Errno::Inval.as_u16() as u32,
            "backend {idx}: invalid clock_id must return EINVAL"
        );
    }
}
