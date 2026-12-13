#![forbid(unsafe_code)]
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::Instant;
use wasmtime::*;

#[derive(Default)]
struct Slot {
    request: Option<i32>,
    reply: Option<i32>,
}
type Shared = Arc<Mutex<Slot>>;

struct State {
    slot: Shared,
    nested_alloc: bool,
}

/// Pending until the driver has put a reply in the slot.
struct AwaitReply(Shared);
impl Future for AwaitReply {
    type Output = i32;
    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<i32> {
        match self.0.lock().unwrap().reply.take() {
            Some(v) => Poll::Ready(v),
            None => Poll::Pending,
        }
    }
}

#[derive(Debug)]
enum Step {
    NeedsHost(i32),
    Yielded,
    Done(std::result::Result<i32, String>),
}

struct StepMachine {
    slot: Shared,
    fut: Pin<Box<dyn Future<Output = Result<(i32, u64)>> + Send>>,
}

impl StepMachine {
    fn start(pre: &InstancePre<State>, engine: &Engine, export: &'static str, arg: i32, fuel: u64, slice: Option<u64>, nested_alloc: bool) -> StepMachine {
        let slot: Shared = Arc::default();
        let mut store = Store::new(engine, State { slot: slot.clone(), nested_alloc });
        let pre = pre.clone();
        let fut = Box::pin(async move {
            store.set_fuel(fuel)?;
            store.fuel_async_yield_interval(slice)?;
            store.set_epoch_deadline(u64::MAX / 2);
            let inst = pre.instantiate_async(&mut store).await?;
            let f = inst.get_typed_func::<i32, i32>(&mut store, export)?;
            let r = f.call_async(&mut store, arg).await;
            let used = fuel - store.get_fuel().unwrap_or(0);
            r.map(|v| (v, used))
        });
        StepMachine { slot, fut }
    }
    fn step(&mut self, reply: Option<i32>) -> Step {
        if let Some(r) = reply {
            self.slot.lock().unwrap().reply = Some(r);
        }
        let mut cx = Context::from_waker(Waker::noop());
        match self.fut.as_mut().poll(&mut cx) {
            Poll::Ready(Ok((v, _))) => Step::Done(Ok(v)),
            Poll::Ready(Err(e)) => Step::Done(Err(format!("{e:#}"))),
            Poll::Pending => match self.slot.lock().unwrap().request.take() {
                Some(q) => Step::NeedsHost(q),
                None => Step::Yielded,
            },
        }
    }
}

const WAT: &str = r#"
(module
  (import "host" "call" (func $call (param i32) (result i32)))
  (memory (export "memory") 1)
  (global $allocs (mut i32) (i32.const 0))
  (func (export "host_alloc") (param i32) (result i32)
    (global.set $allocs (i32.add (global.get $allocs) (i32.const 1)))
    (i32.const 1024))
  (func $deep (param $d i32) (param $x i32) (result i32)
    (if (result i32) (i32.eqz (local.get $d))
      (then (call $call (local.get $x)))
      (else (i32.add (i32.const 1) (call $deep (i32.sub (local.get $d) (i32.const 1)) (local.get $x))))))
  (func (export "run") (param $n i32) (result i32)
    (local $i i32) (local $sum i32)
    (loop $l
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (local.set $sum (i32.add (local.get $sum) (call $deep (i32.const 60) (local.get $i))))
      (br_if $l (i32.lt_u (local.get $i) (local.get $n))))
    (i32.sub (local.get $sum) (i32.mul (local.get $n) (i32.const 60))))
  (func (export "spin") (param i32) (result i32) (loop $l (br $l)) (i32.const 0))
  (func (export "trap3") (param i32) (result i32)
    (drop (call $call (i32.const 1))) (drop (call $call (i32.const 2))) (drop (call $call (i32.const 3)))
    unreachable)
)"#;

fn engine(instances: u32, stacks: u32) -> Engine {
    let mut pool = PoolingAllocationConfig::new();
    pool.total_core_instances(instances)
        .total_memories(2 * instances)
        .total_tables(instances)
        .total_gc_heaps(instances)
        .total_stacks(stacks)
        .async_stack_keep_resident(0);
    let mut c = Config::new();
    c.consume_fuel(true)
        .epoch_interruption(true)
        .wasm_exceptions(true)
        .wasm_gc(false)
        .macos_use_mach_ports(false)
        .async_stack_zeroing(true)
        .allocation_strategy(InstanceAllocationStrategy::Pooling(pool));
    Engine::new(&c).unwrap()
}

fn linker(engine: &Engine) -> Linker<State> {
    let mut l = Linker::new(engine);
    l.func_wrap_async("host", "call", |mut caller: Caller<'_, State>, (x,): (i32,)| {
        Box::new(async move {
            let slot = caller.data().slot.clone();
            slot.lock().unwrap().request = Some(x);
            let reply = AwaitReply(slot).await;
            if caller.data().nested_alloc {
                let alloc = caller.get_export("host_alloc").unwrap().into_func().unwrap();
                let alloc = alloc.typed::<i32, i32>(&caller)?;
                alloc.call_async(&mut caller, 16).await?;
            }
            Ok(reply)
        })
    })
    .unwrap();
    l
}

fn drive(m: &mut StepMachine) -> (std::result::Result<i32, String>, u32, u32) {
    let (mut hosts, mut yields) = (0, 0);
    let mut reply = None;
    loop {
        match m.step(reply.take()) {
            Step::NeedsHost(q) => { hosts += 1; reply = Some(q); }
            Step::Yielded => yields += 1,
            Step::Done(r) => return (r, hosts, yields),
        }
    }
}

fn rss_kib() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    s.lines().find(|l| l.starts_with("VmRSS")).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap()
}

fn assert_send<T: Send>(_: &T) {}

fn main() {
    let module_engine = engine(1, 2);
    let module = Module::new(&module_engine, wat::parse_str(WAT).unwrap()).unwrap();
    let pre = linker(&module_engine).instantiate_pre(&module).unwrap();

    // 1. host calls through 60 wasm frames, no nested alloc
    let mut m = StepMachine::start(&pre, &module_engine, "run", 100, 10_000_000, None, false);
    assert_send(&m);
    println!("1 run(100) deep=60: {:?}", drive(&mut m));
    drop(m);

    // 2. nested host_alloc.call_async, stacks=2
    let mut m = StepMachine::start(&pre, &module_engine, "run", 100, 10_000_000, None, true);
    println!("2 nested alloc, total_stacks=2: {:?}", drive(&mut m));
    drop(m);

    // 3. nested host_alloc.call_async, stacks=1
    let e1 = engine(1, 1);
    let module1 = Module::new(&e1, wat::parse_str(WAT).unwrap()).unwrap();
    let pre1 = linker(&e1).instantiate_pre(&module1).unwrap();
    let mut m = StepMachine::start(&pre1, &e1, "run", 3, 10_000_000, None, true);
    println!("3 nested alloc, total_stacks=1: {:?}", drive(&mut m));
    drop(m);
    let mut m = StepMachine::start(&pre1, &e1, "run", 3, 10_000_000, None, false);
    println!("3b no nested alloc, total_stacks=1: {:?}", drive(&mut m));
    drop(m);

    // 4. fuel slices on a spin, exact out-of-fuel
    let mut m = StepMachine::start(&pre, &module_engine, "spin", 0, 50_000, Some(10_000), false);
    println!("4 spin fuel=50k slice=10k: {:?}", drive(&mut m));
    drop(m);

    // 5. trap after 3 host calls
    let mut m = StepMachine::start(&pre, &module_engine, "trap3", 0, 1_000_000, None, false);
    println!("5 trap3: {:?}", drive(&mut m));
    drop(m);

    // 6. an epoch interrupt stops a spin that has no fuel slice (deadline of one tick)
    let eng = module_engine.clone();
    let t = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(20)); for _ in 0..4 { eng.increment_epoch(); } });
    let t0 = Instant::now();
    let slot: Shared = Arc::default();
    let mut store = Store::new(&module_engine, State { slot: slot.clone(), nested_alloc: false });
    let pre2 = pre.clone();
    let fut = Box::pin(async move {
        store.set_fuel(u64::MAX / 4)?;
        store.set_epoch_deadline(1);
        let inst = pre2.instantiate_async(&mut store).await?;
        let f = inst.get_typed_func::<i32, i32>(&mut store, "spin")?;
        let r = f.call_async(&mut store, 0).await;
        r.map(|v| (v, 0u64))
    });
    let mut m = StepMachine { slot, fut };
    let r = drive(&mut m);
    t.join().unwrap();
    println!("6 epoch interrupt: {:?} after {:?}", r.0.map_err(|e| e.lines().last().unwrap_or("").to_string()), t0.elapsed());
    drop(m);

    // 7. drop mid-suspend 500x on a 1-slot pool; the slot must come back each time
    let before = rss_kib();
    for i in 0..500 {
        let mut m = StepMachine::start(&pre, &module_engine, "run", 1000, 100_000_000, None, false);
        let mut reply = None;
        for _ in 0..50 {
            match m.step(reply.take()) { Step::NeedsHost(q) => reply = Some(q), s => panic!("iter {i}: {s:?}") }
        }
        drop(m);
    }
    let mut m = StepMachine::start(&pre, &module_engine, "run", 5, 1_000_000, None, false);
    println!("7 500x drop mid-suspend, then run: {:?}; rss {} -> {} KiB", drive(&mut m), before, rss_kib());
    drop(m);

    // 8. the same machine stepped on many OS threads
    let mut m = StepMachine::start(&pre, &module_engine, "run", 40, 10_000_000, None, true);
    let mut reply = None;
    let mut threads = std::collections::HashSet::new();
    let out = loop {
        let (mm, s, id) = std::thread::spawn(move || { let s = m.step(reply.take()); (m, s, std::thread::current().id()) }).join().unwrap();
        m = mm; threads.insert(id);
        match s { Step::NeedsHost(q) => reply = Some(q), Step::Yielded => {}, Step::Done(r) => break r }
    };
    println!("8 stepped on {} threads: {:?}", threads.len(), out);
    drop(m);

    // 9. per-step cost
    let n = 20_000;
    let mut m = StepMachine::start(&pre, &module_engine, "run", n, u64::MAX / 4, None, false);
    let t0 = Instant::now();
    let r = drive(&mut m);
    let dt = t0.elapsed();
    println!("9 {} steps in {:?} = {:.3} us/step ({:?})", r.1, dt, dt.as_secs_f64() * 1e6 / r.1 as f64, r.0);
}
