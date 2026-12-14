gpui: Expose `App::open_window_sync` for hosts that need the first draw and
window handle before returning to the event loop. It rejects requests during
shutdown like `App::open_window`.
