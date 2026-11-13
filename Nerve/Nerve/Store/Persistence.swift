import Foundation

/// Nerve does **not** persist subjects, timelines, or pending actions.
/// This helper only removes any leftover Application Support files from older builds.
enum Persistence {
    static func wipeLegacyDiskStoreIfPresent() {
        let fm = FileManager.default
        guard let base = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first else {
            return
        }
        let dir = base.appendingPathComponent("Nerve", isDirectory: true)
        guard fm.fileExists(atPath: dir.path) else { return }
        try? fm.removeItem(at: dir)
    }
}

/// The settings blob is written by Nerve.app and by Nerve Settings (the GPUI
/// preview's helper), and neither reloads it while running. The GPUI preview
/// only reads it — again whenever its bytes change, polled every 400 ms while
/// its helper is open and every 2 s otherwise — and keeps its own choices
/// outside it (``PreviewOverride``). A writer therefore stores only the fields
/// it changed itself and keeps what is on disk for the rest, so a stale copy
/// in one process cannot undo another's change.
enum SettingsBlob {
    /// - Parameters:
    ///   - current: this process's settings, encoded.
    ///   - baseline: what this process last loaded or wrote; `nil` on first write.
    ///   - stored: what is in `UserDefaults` right now.
    static func merged(current: Data, baseline: Data?, stored: Data?) -> Data {
        guard let baseline, let stored,
              var result = object(current), let base = object(baseline), let theirs = object(stored)
        else { return current }
        for key in Set(result.keys).union(base.keys) where same(result[key], base[key]) {
            if let value = theirs[key] { result[key] = value }
        }
        return (try? JSONSerialization.data(withJSONObject: result, options: [.sortedKeys])) ?? current
    }

    /// Whether this process changed `key` since `baseline`.
    static func changed(_ key: String, current: Data, baseline: Data?) -> Bool {
        guard let baseline, let mine = object(current), let base = object(baseline) else { return true }
        return !same(mine[key], base[key])
    }

    private static func object(_ data: Data) -> [String: Any]? {
        (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
    }

    private static func same(_ a: Any?, _ b: Any?) -> Bool {
        switch (a, b) {
        case (nil, nil): return true
        case let (a?, b?): return (a as AnyObject).isEqual(b)
        default: return false
        }
    }
}

/// The GPUI preview's own keys beside the blob. It never writes the blob, so
/// it leaves these choices here and reads each over the blob field it stands
/// for. `SettingsStore` absorbs them when it loads, and a write clears a key
/// only when it stores that field of its own process's (``replaced(current:baseline:)``),
/// so a choice the preview made after this process loaded survives.
/// `nerve.gpui.fitPanel` is not here: Swift has no such setting, so it stays
/// the preview's alone.
enum PreviewOverride: String, CaseIterable {
    case panelGroupMode = "nerve.gpui.panelGroupMode"
    case panelWidth = "nerve.gpui.panelWidth"
    case panelHeight = "nerve.gpui.panelHeight"
    /// Only ever written `true`: the preview finished its first-run coach.
    case hasCompletedFirstRun = "nerve.gpui.hasCompletedFirstRun"

    /// The blob field the key stands for.
    var field: String {
        switch self {
        case .panelGroupMode: "panelGroupMode"
        case .panelWidth: "panelWidth"
        case .panelHeight: "panelHeight"
        case .hasCompletedFirstRun: "hasCompletedFirstRun"
        }
    }

    /// The keys a write of `current` replaces: those whose field this process
    /// changed since `baseline` (every key on a first write).
    static func replaced(current: Data, baseline: Data?) -> [PreviewOverride] {
        allCases.filter { SettingsBlob.changed($0.field, current: current, baseline: baseline) }
    }
}
