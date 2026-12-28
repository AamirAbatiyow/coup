use coup_bitpack::{play_fast, PackedState, DEFAULT_STEP_CAP};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountingAlloc;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNTING.with(|flag| {
            if flag.get() {
                ALLOCS.fetch_add(1, Ordering::Relaxed);
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

#[test]
fn transitions_do_not_allocate() {
    let mut state = PackedState::new_game(4, 123).unwrap();
    let mv = state.legal_moves().as_slice()[0];
    state = state.apply(mv).unwrap();

    COUNTING.with(|flag| flag.set(false));
    ALLOCS.store(0, Ordering::SeqCst);
    COUNTING.with(|flag| flag.set(true));
    for i in 0..2_000u32 {
        if state.is_over() {
            state = PackedState::new_game(4, 500 + i as u64).unwrap();
        }
        let moves = state.legal_moves();
        let mv = moves.as_slice()[i as usize % moves.len()];
        state = state.apply(mv).unwrap();
        let _ = state.check_invariants();
    }
    let fast = play_fast(6, 99, DEFAULT_STEP_CAP);
    COUNTING.with(|flag| flag.set(false));

    assert!(fast.finished);
    assert_eq!(
        ALLOCS.load(Ordering::SeqCst),
        0,
        "transition path allocated"
    );
}
