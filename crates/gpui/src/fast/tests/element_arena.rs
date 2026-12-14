use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
    ptr,
    rc::Rc,
};

use super::{ElementArenaContext, INSTALLED};
use crate::{
    arena::Arena,
    window::{ELEMENT_ARENA, ElementArenaScope, draw_in_progress, with_element_arena},
};

thread_local! {
    static HOST_CURRENT: Cell<*const c_void> = const { Cell::new(ptr::null()) };
    static HOST_FALLBACK: RefCell<Arena> = RefCell::new(Arena::new(1024));
}

unsafe extern "C-unwind" fn host_current() -> *const c_void {
    HOST_CURRENT.with(Cell::get)
}

unsafe extern "C-unwind" fn host_replace_current(arena: *const c_void) -> *const c_void {
    HOST_CURRENT.with(|current| current.replace(arena))
}

unsafe extern "C-unwind" fn host_fallback() -> *const c_void {
    HOST_FALLBACK.with(|arena| ptr::from_ref(arena).cast())
}

const HOST: ElementArenaContext = ElementArenaContext {
    read_current: host_current,
    replace_current: host_replace_current,
    fallback: host_fallback,
};

struct TestHost {
    current: *const c_void,
    installed: Option<ElementArenaContext>,
}

impl TestHost {
    fn set_up() -> Self {
        Self {
            current: HOST_CURRENT.with(Cell::get),
            installed: INSTALLED.with(Cell::get),
        }
    }
}

impl Drop for TestHost {
    fn drop(&mut self) {
        HOST_CURRENT.with(|current| current.set(self.current));
        INSTALLED.with(|installed| installed.set(self.installed));
    }
}

struct DropProbe(Rc<Cell<usize>>);

impl Drop for DropProbe {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

fn allocate(drops: &Rc<Cell<usize>>) {
    with_element_arena(|arena| arena.alloc(|| DropProbe(drops.clone())));
}

#[test]
fn element_arena_context_uses_host_fallback_when_idle() {
    let _host = TestHost::set_up();
    let local_drops = Rc::new(Cell::new(0));
    allocate(&local_drops);
    ELEMENT_ARENA.with(|arena| arena.borrow_mut().clear());
    assert_eq!(local_drops.get(), 1);

    // SAFETY: These callbacks use separate TLS in this binary with the same layout.
    unsafe { HOST.install() };
    assert!(!draw_in_progress());

    let host_drops = Rc::new(Cell::new(0));
    allocate(&host_drops);
    HOST_FALLBACK.with(|arena| arena.borrow_mut().clear());
    assert_eq!(host_drops.get(), 1);
}

#[test]
fn element_arena_context_joins_an_active_host_and_restores_it_after_reentry() {
    let outer = RefCell::new(Arena::new(1024));
    let nested = RefCell::new(Arena::new(1024));
    let _host = TestHost::set_up();
    HOST_CURRENT.with(|current| current.set(ptr::from_ref(&outer).cast()));
    outer.borrow_mut().begin_scope();
    // SAFETY: This idle copy joins a live host draw. The matching callbacks and
    // their TLS stay loaded, and TestHost restores the pointer before outer drops.
    unsafe { HOST.install() };
    assert!(draw_in_progress());

    let host_drops = Rc::new(Cell::new(0));
    let nested_drops = Rc::new(Cell::new(0));
    allocate(&host_drops);

    // SAFETY: This guard ends on this stack before either arena leaves scope.
    let same_arena = unsafe { ElementArenaScope::enter(&outer) };
    allocate(&host_drops);
    let _clear = same_arena.exit(&outer);
    outer.borrow_mut().clear();
    assert_eq!(host_drops.get(), 0);

    let result = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: This guard is unwound before the enclosing host draw ends.
        let _scope = unsafe { ElementArenaScope::enter(&nested) };
        allocate(&nested_drops);
        panic!("nested draw failed");
    }));
    assert!(result.is_err());
    assert!(draw_in_progress());
    allocate(&host_drops);

    nested.borrow_mut().clear();
    assert_eq!(nested_drops.get(), 1);
    assert_eq!(host_drops.get(), 0);

    HOST_CURRENT.with(|current| current.set(ptr::null()));
    outer.borrow_mut().end_scope();
    outer.borrow_mut().clear();
    assert_eq!(host_drops.get(), 3);
    assert!(!draw_in_progress());
}
