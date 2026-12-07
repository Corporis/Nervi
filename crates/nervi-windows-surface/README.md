# Nervi on Windows

Run `powershell -File scripts/nervi.ps1 -Build -Run` from the repository root. The GPUI panel and Settings share their views with macOS and connect to the hub beside the executable.

Click the tray ribbon to toggle the job panel. Right-click for Show Panel, Keep Awake, Settings, About, and Quit. Closing the panel leaves the tray and its hub subscription running. Enable **Ctrl+Alt+N** in Settings to toggle the panel from the keyboard, including when the idle ribbon is hidden.

The panel supports grouping, filtering, expansion, Open, Copy and Log. Settings controls ribbon motion, panel layout, status colors, notification rules and quiet hours. Windows delivers notifications when allowed in system settings. Clicking a notification opens the job’s target or reveals the job in the panel. Existing Windows notification preferences are imported on first launch.

Keep Awake prevents idle sleep while local agents work and releases the request on pause, hub disconnect, or low battery. Windows controls closed-lid sleep through its power settings.

Use `-Install` for the Start menu shortcut, or run the two executables from the unpacked Windows artifact. Use `-Help` for test, demo and uninstall commands.
