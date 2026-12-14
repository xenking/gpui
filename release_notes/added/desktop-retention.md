gpui: Enable `desktop-retention` to redraw changed views without rebuilding
unaffected ancestors. Views must notify on changes outside GPUI's tracked
entities, globals and scroll state. Full window refreshes bypass the cache.
