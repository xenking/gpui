gpui: Keep the Desktop retained renderer for incremental updates. Preserve
focused shortcuts and hover groups when a parent redraws. Hidden subtrees
no longer dispatch actions, and retrying prepaint keeps listeners intact.
