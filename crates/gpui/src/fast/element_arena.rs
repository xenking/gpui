use std::{cell::Cell, cell::RefCell, ffi::c_void, ptr};

use crate::{
    arena::Arena,
    window::{CURRENT_ELEMENT_ARENA, ELEMENT_ARENA},
};

thread_local! {
    static INSTALLED: Cell<Option<ElementArenaContext>> = const { Cell::new(None) };
}

/// The thread-local element arena shared by a host and its dynamically loaded GPUI copies.
///
/// This table contains callbacks, not an App or an arena pointer. Each callback resolves
/// storage for its calling thread.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ElementArenaContext {
    read_current: unsafe extern "C-unwind" fn() -> *const c_void,
    replace_current: unsafe extern "C-unwind" fn(*const c_void) -> *const c_void,
    fallback: unsafe extern "C-unwind" fn() -> *const c_void,
}

const LOCAL: ElementArenaContext = ElementArenaContext {
    read_current: local_current,
    replace_current: local_replace_current,
    fallback: local_fallback,
};

impl ElementArenaContext {
    /// Returns the installed context, or a table for this GPUI copy's own thread locals.
    pub fn current() -> Self {
        INSTALLED.with(|context| context.get().unwrap_or(LOCAL))
    }

    /// Installs the host's context in this GPUI copy on the calling thread.
    /// Install it before constructing elements or rendering in the plugin, on
    /// every thread using the plugin. The host may already be in a draw.
    /// Reinstalling the same context is harmless.
    ///
    /// # Safety
    ///
    /// All copies must use the same GPUI source, Rust toolchain and settings
    /// affecting the layout of `Arena`, `RefCell` and allocated element types.
    /// This is not a stable ABI between versions. The callback module must stay
    /// loaded while the context is installed or a draw scope still uses it.
    /// Modules containing allocated elements' code must stay loaded until those
    /// elements are dropped. Do not switch this copy to a different context
    /// while it has an active draw scope or any live arena allocations.
    pub unsafe fn install(self) {
        INSTALLED.with(|context| context.set(Some(self)));
    }
}

unsafe extern "C-unwind" fn local_current() -> *const c_void {
    CURRENT_ELEMENT_ARENA.with(|current| current.get().map_or(ptr::null(), |arena| arena.cast()))
}

unsafe extern "C-unwind" fn local_replace_current(arena: *const c_void) -> *const c_void {
    CURRENT_ELEMENT_ARENA.with(|current| {
        current
            .replace((!arena.is_null()).then_some(arena.cast()))
            .map_or(ptr::null(), |previous| previous.cast())
    })
}

unsafe extern "C-unwind" fn local_fallback() -> *const c_void {
    ELEMENT_ARENA
        .try_with(|arena| ptr::from_ref(arena).cast())
        .unwrap_or(ptr::null())
}

pub(crate) fn draw_in_progress() -> bool {
    // SAFETY: The local table is always compatible. Installation requires the
    // same of the replacement and requires its module to remain loaded.
    unsafe { !(ElementArenaContext::current().read_current)().is_null() }
}

#[inline(never)]
pub(crate) fn with_element_arena_erased(callback: &mut dyn FnMut(&mut Arena)) -> Option<()> {
    let context = INSTALLED
        .try_with(|context| context.get().unwrap_or(LOCAL))
        .ok()?;
    // SAFETY: The tables come from GPUI copies with matching layouts. An active
    // draw keeps its arena alive until it returns, and fallback storage lives in
    // the calling thread's TLS. A null fallback means that TLS is being destroyed.
    let arena = unsafe {
        let current = (context.read_current)();
        let selected = if current.is_null() {
            (context.fallback)()
        } else {
            current
        };
        selected.cast::<RefCell<Arena>>().as_ref()?
    };
    callback(&mut arena.borrow_mut());
    Some(())
}

pub(crate) struct PreviousArena {
    context: ElementArenaContext,
    previous: *const c_void,
}

impl PreviousArena {
    /// # Safety
    ///
    /// Keep `arena` alive at the same address until `restore` and restore
    /// through this token exactly once in reverse order of entry.
    pub(crate) unsafe fn enter(arena: &RefCell<Arena>) -> Self {
        let context = ElementArenaContext::current();
        // SAFETY: The context resolves compatible TLS on this thread, and the
        // caller keeps the arena alive until the previous pointer is restored.
        let previous = unsafe { (context.replace_current)(ptr::from_ref(arena).cast()) };
        Self { context, previous }
    }

    pub(crate) fn restore(&self) {
        // SAFETY: Scopes are nested and keep their arenas alive. Restore via the
        // same table so entry and exit operate on the same TLS even across copies.
        unsafe { (self.context.replace_current)(self.previous) };
    }
}

#[cfg(test)]
#[path = "tests/element_arena.rs"]
mod tests;
