gpui_platform_linux: Touchpad pinches on Wayland and X11 now pan and zoom
together. Zoom deltas are relative to the previous update, and interrupted
pinches report `TouchPhase::Cancelled`.
