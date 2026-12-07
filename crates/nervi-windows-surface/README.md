# Nervi on Windows

Run `powershell -File scripts/nervi.ps1 -Build -Run` from the repository root. The GPUI panel and its tray icon use the hub beside the executable. Click the tray icon to toggle the job panel. Right-click it for grouping by machine, priority or status, notification preferences, start at login, and Quit. Closing the panel leaves the tray active.

Open, Copy and Log use the job’s navigation data. Windows notifications are opt-in. The hub chooses the destination for each notification and receives the delivery result. Clicking a notification opens its job.

Use `-Install` for the Start menu shortcut, or run the two executables from the unpacked Windows artifact. Use `-Help` for test, demo and uninstall commands.
