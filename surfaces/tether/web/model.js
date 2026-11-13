/* Structured display contract, mirrored from nerve-surface-core/src/status.rs. */
(function (root) {
  const order = ['problem', 'attention', 'waiting', 'running', 'monitor', 'success', 'inactive'];
  const labels = ['Problem', 'Needs you', 'Waiting', 'Running', 'Monitor', 'Completed', 'Ready / idle'];
  // The product palette: problem, attention, waiting, running, monitor, success, idle.
  const colors = [0xFF3B30, 0xFF9F0A, 0x8E8E93, 0x0A84FF, 0xBF5AF2, 0x30D158, 0x8E8E93];
  const statusPhrases = new Set(['active', 'actived', 'turn complete', 'turn completed',
    'needs you', 'needs attention', 'running', 'completed', 'waiting', 'problem', 'monitor',
    'ready / idle', 'ready', 'approval needed', 'input needed', 'review needed', 'decision needed']);
  function classify(job) { return job.display?.status || 'inactive'; }
  function jobs(frame) {
    if (frame?.protocolVersion !== 2) throw new Error('Upgrade Nerve hub: protocol version 2 required');
    if (!Array.isArray(frame.jobs) || typeof frame.hubInstanceId !== 'string'
      || !Number.isSafeInteger(frame.revision) || frame.revision < 0
      || frame.jobs.some(job => !job || typeof job.id !== 'string' || !job.display
        || !order.includes(job.display.status)
        || (Array.isArray(job.timeline) && job.timeline.some(entry => !entry || typeof entry !== 'object')))
      || (frame.machines !== undefined && (!Array.isArray(frame.machines)
        || frame.machines.some(machine => !machine || typeof machine !== 'object')))
      || new Set(frame.jobs.map(job => job.id)).size !== frame.jobs.length) throw new Error('Invalid hub snapshot');
    return frame.jobs.map(job => ({...job, status: classify(job)}));
  }
  function select(jobs, filter = 'all', query = '') {
    const needle = query.trim().toLocaleLowerCase();
    return jobs.filter(job => (filter === 'all' || job.status === filter)
      && (!needle || [job.name, job.display.machineLabel, job.producer?.name,
        job.producer?.id, job.location?.openURL, job.location?.logPath, job.location?.focusHint,
        activity(job)].some(value => typeof value === 'string' && value.toLocaleLowerCase().includes(needle))));
  }
  const motionStyles = ['transitionsOnly', 'breathe', 'shimmer', 'statusPulse', 'full'];
  function preferences(raw = {}) {
    const clamp = (value, min, max, fallback) => Number.isFinite(value) ? Math.min(max, Math.max(min, value)) : fallback;
    const palette = order.map((status, index) => {
      const rgb = raw.statusColors?.[status];
      if (!rgb || ![rgb.r, rgb.g, rgb.b].every(Number.isFinite)) return colors[index];
      return [rgb.r, rgb.g, rgb.b].reduce((color, channel) => color * 256 + Math.round(clamp(channel, 0, 1, 0) * 255), 0);
    });
    const columns = ['name', 'summary', 'machine', 'updated'].filter(column =>
      Array.isArray(raw.panelColumns) && raw.panelColumns.includes(column));
    return { palette, length: clamp(raw.ribbonLengthScale, .5, 4, 1.6),
      thickness: clamp(raw.ribbonThickness, 3, 12, 7), hideWhenIdle: raw.hideWhenIdle === true,
      animationsEnabled: raw.animationsEnabled !== false, respectSystemReduceMotion: raw.respectSystemReduceMotion !== false,
      motion: motionStyles.includes(raw.ribbonMotionStyle) ? raw.ribbonMotionStyle : 'transitionsOnly',
      rootsOnly: raw.ribbonRootsOnly !== false,
      group: groupModes.some(mode => mode.id === raw.panelGroupMode) ? raw.panelGroupMode : 'priority',
      columns: columns.length ? columns : ['name', 'summary', 'updated'],
      members: ['never', 'attention', 'all'].includes(raw.panelMemberVisibility) ? raw.panelMemberVisibility : 'attention' };
  }
  function notificationPreferences(raw = {}, authorized, utcOffsetMinutes) {
    const flags = {
      ask: raw.notifyRequired !== false, urgent: raw.notifyUrgent !== false,
      failure: raw.notifyFailure !== false, unresponsive: raw.notifyUnresponsive !== false,
      longSuccess: raw.notifyLongSuccess !== false, turnComplete: raw.notifyTurnComplete !== false,
    };
    return { ...flags, enabled: authorized && raw.notificationsPaused !== true && Object.values(flags).some(Boolean),
      sound: raw.notificationSoundEnabled !== false, longSuccessSeconds: raw.longTaskSuccessThresholdSeconds ?? 300,
      dndEnabled: raw.dndEnabled === true, dndStart: raw.dndStartMinutes ?? 1320, dndEnd: raw.dndEndMinutes ?? 480,
      utcOffsetMinutes, mutedSources: raw.mutedSourceIds ?? [], mutedProjects: raw.mutedProjectIds ?? [] };
  }
  // `problem` is a failure the host should say beside the counts, such as hub
  // notification settings that could not be sent.
  function status(jobs, connected, summary = {}, prefs = preferences(), reducedMotion = false, problem = '') {
    const counts = order.map(name => summary.counts?.[name] || 0);
    const total = summary.total || 0;
    // Same length curve and default scale as the macOS ribbon, minus its 2pt inset on each side.
    const factor = [0, .18, .32, .44, .54, .62, .72, .72, .82, .82, .9, .9, .9][total]
      ?? Math.min(1, .9 + (total - 12) * .005);
    const width = connected && total > 0
      ? Math.min(120, Math.round(Math.max(16, (28 + 72 * factor) * prefs.length)))
      : Math.max(16, Math.round(22 * prefs.length));
    const animate = prefs.animationsEnabled && !(prefs.respectSystemReduceMotion && reducedMotion);
    const motion = animate ? prefs.motion : 'none';
    return {
      label: (connected ? `Nerve · ${total} jobs · ${counts[1]} need you · ${counts[3]} running` : 'Nerve · Disconnected')
        + (problem ? ` · ${problem}` : ''),
      hidden: connected && total === 0 && prefs.hideWhenIdle,
      segments: connected ? ribbonSegments(jobs, prefs) : [],
      ribbon: { width: width - 4, thickness: prefs.thickness, motion,
        idleColor: prefs.palette[order.indexOf('inactive')] }
    };
  }
  function ribbonSegments(jobs, prefs) {
    const runs = [];
    const counts = new Map();
    let total = 0;
    const roots = jobs.filter(job => job.display.role !== 'member');
    const ordered = sections(roots, prefs.group).flatMap(section => section.jobs);
    const listed = new Set(ordered);
    for (const job of [...ordered, ...jobs.filter(job => !listed.has(job))]) {
      const status = classify(job);
      if (!job.display.paintsRibbon && (prefs.rootsOnly || job.display.role !== 'member'
        || !['attention', 'problem'].includes(status))) continue;
      counts.set(status, (counts.get(status) || 0) + 1);
      total++;
      if (runs.at(-1)?.[0] === status) runs.at(-1)[1]++;
      else runs.push([status, 1]);
    }
    // The host accepts 32 segments. Preserve every color in first-seen order on crowded ribbons.
    const visible = runs.length <= 32 ? runs : [...counts];
    let reserved = 0, freeCount = 0;
    const minima = visible.map(([status, count]) => {
      if (status === 'problem' || status === 'attention' || status === 'success') {
        const weight = Math.max(count / total, status === 'success' ? .10 : .12);
        reserved += weight;
        return weight;
      }
      freeCount += count;
      return 0;
    });
    return visible.map(([status, count], index) => ({
      color: prefs.palette[order.indexOf(status)], status,
      weight: minima[index] || count / freeCount * Math.max(.0001, 1 - reserved)
    }));
  }
  function isStatusPhrase(value) { return statusPhrases.has(value.trim().toLowerCase()); }
  function activity(job) { return job.display?.activity || ''; }
  // What the list says when a search or the whole queue is empty.
  const groupModes = [
    { id: 'machine', title: 'Machine' },
    { id: 'priority', title: 'Priority' },
    { id: 'status', title: 'Status' },
  ];
  const prioritySections = [
    ['attention', 'Needs you'],
    ['active', 'Active'],
    ['recent', 'Turn complete'],
  ];
  // Priority and status follow the Hub's section and status ranks.
  function sections(jobs, mode = 'machine', machines = [], includeEmpty = false) {
    const roster = Array.isArray(machines) ? machines : [];
    if (mode === 'priority') {
      return prioritySections.flatMap(([id, title]) => {
        const rows = jobs.filter(job => job.display?.section === id);
        return rows.length ? [{ id, title, jobs: rows }] : [];
      });
    }
    if (mode === 'status') {
      return order.flatMap((status, index) => {
        const rows = jobs.filter(job => (job.display?.status || job.status) === status);
        return rows.length ? [{ id: 'status:' + status, title: labels[index], jobs: rows }] : [];
      });
    }
    const groups = new Map();
    for (const job of jobs) {
      const id = job.display?.machineGroup || 'unknown';
      if (!groups.has(id)) groups.set(id, { id, title: job.display?.machineLabel || 'unknown', jobs: [] });
      groups.get(id).jobs.push(job);
    }
    if (includeEmpty) {
      for (const machine of roster) {
        if (!machine || machine.state !== 'connected') continue;
        const id = machine.machineId || machine.id;
        if (id && !groups.has(id)) groups.set(id, { id, title: machine.host || id, jobs: [] });
      }
    }
    return [...groups.values()].sort((a, b) => a.title.localeCompare(b.title, undefined, { sensitivity: 'accent' }));
  }
  function tallies(summary) {
    return { running: summary?.counts?.running ?? 0, attention: summary?.counts?.attention ?? 0 };
  }
  function taskTree(jobs, selected, machines, mode, includeEmpty, memberVisibility, focusedId) {
    const matches = new Set(selected.map(job => job.id));
    const children = new Map();
    for (const job of jobs) {
      if (job.display.role !== 'member' || !job.display.groupId) continue;
      if (job.id !== focusedId && (!matches.has(job.id) || memberVisibility === 'never'
        || (memberVisibility === 'attention' && !['attention', 'problem'].includes(job.status)))) continue;
      if (!children.has(job.display.groupId)) children.set(job.display.groupId, []);
      children.get(job.display.groupId).push(job);
    }
    const roots = jobs.filter(job => job.display.role !== 'member' &&
      (matches.has(job.id) || children.has(job.id)));
    return { groups: sections(roots, mode, machines, includeEmpty), children };
  }
  function listEmptyCopy(filter, query, total) {
    if (String(query || '').trim()) return 'No matching jobs';
    const phrases = {
      problem: 'No problem jobs',
      attention: 'Nothing needs you',
      waiting: 'Nothing waiting',
      running: 'Nothing running',
      monitor: 'Nothing to monitor',
      success: 'Nothing completed',
      inactive: 'Nothing idle',
    };
    if (filter && filter !== 'all') return phrases[filter] || 'No matching jobs';
    return total > 0 ? 'No matching jobs' : 'No active jobs';
  }
  // Where a click should land: the terminal the hub named, else the workspace.
  function jump(job) {
    const terminal = job?.extensions?.terminal;
    const host = terminal?.host;
    const device = terminal?.terminal;
    const target = typeof host === 'string' && typeof device === 'string' ? { host, terminal: device } : null;
    const directory = typeof job?.context?.workspace === 'string' ? job.context.workspace : '';
    const url = typeof job?.location?.openURL === 'string' ? job.location.openURL : '';
    const prompt = typeof job?.extensions?.lastPrompt === 'string' ? job.extensions.lastPrompt : '';
    return { target, directory, url, prompt };
  }
  function tabIndicators(frame, palette = colors) {
    return (frame.tabIndicators || []).flatMap(item => {
      const index = order.indexOf(item.status);
      return index < 0 ? [] : [{target:item.target, color:palette[index], label:item.label}];
    });
  }
  // Hub commands addressed to this instance. `seen` drops a repeat of the same id.
  function takeNotifications(frame, instanceId, seen) {
    if (!seen || typeof seen.has !== 'function' || typeof seen.add !== 'function') return [];
    const events = Array.isArray(frame?.notifications) ? frame.notifications : [];
    const fresh = [];
    for (const event of events) {
      if (!event || event.target !== instanceId || typeof event.id !== 'string' || !event.id || seen.has(event.id)) continue;
      if (seen.size > 200) seen.delete(seen.values().next().value);
      seen.add(event.id);
      const plain = value => typeof value === 'string' ? value.replace(/[\x00-\x1f\x7f]+/g, ' ').trim() : '';
      const title = Array.from(plain(event.title)).slice(0, 120).join('') || 'Nerve';
      const body = Array.from(plain(event.body)).slice(0, 240).join('');
      fresh.push({ id: event.id, title, body, jobId: event.jobId, sound: event.sound === true });
    }
    return fresh;
  }
  // One JSON value in the plugin's own storage. Writes run in order and a failed
  // write does not block the next; a read that finishes after a newer write is dropped.
  // A failed read is not kept, so the next load asks storage again.
  function pluginValue(storage, key) {
    let generation = 0, loading, writes = Promise.resolve();
    return {
      load(adopt) {
        if (loading) return loading;
        const started = generation;
        const attempt = (async () => {
          const text = await storage?.get(key);
          let value;
          try { value = JSON.parse(text || 'null'); } catch (_) { value = null; }
          if (started === generation) adopt(value);
        })();
        loading = attempt;
        attempt.catch(() => { if (loading === attempt) loading = undefined; });
        return attempt;
      },
      write(text) {
        generation++;
        writes = writes.catch(() => {}).then(() => storage?.set(key, text));
        return writes;
      },
    };
  }
  // UI state only. A companion settings change supersedes an older local choice.
  // `select` rejects when its write fails; a write that `mode` makes on its own
  // reports the failure to `onWriteError`, so the panel can say so either way.
  function groupingPreference(storage, onWriteError = error => console.error('Nerve: could not save grouping preference', error)) {
    const valid = mode => groupModes.some(item => item.id === mode);
    const stored = pluginValue(storage, 'panel.group');
    let saved = null;
    const persist = () => stored.write(saved ? JSON.stringify(saved) : '');
    return {
      load() {
        return stored.load(value => {
          saved = value && valid(value.mode) && (value.settingsGroup === null || valid(value.settingsGroup))
            ? { mode: value.mode, settingsGroup: value.settingsGroup } : null;
        });
      },
      mode(settingsGroup) {
        if (!valid(settingsGroup)) return saved?.mode || 'priority';
        if (saved && saved.settingsGroup === null) {
          saved = { ...saved, settingsGroup };
          persist().catch(onWriteError);
        } else if (saved && saved.settingsGroup !== settingsGroup) {
          saved = null;
          persist().catch(onWriteError);
        }
        return saved?.mode || settingsGroup;
      },
      select(mode, settingsGroup) {
        if (!valid(mode)) return Promise.reject(new Error('Invalid grouping mode'));
        saved = { mode, settingsGroup: valid(settingsGroup) ? settingsGroup : null };
        return persist();
      },
    };
  }
  // The companion settings notificationPreferences reads, and what each may hold.
  const isFlag = value => typeof value === 'boolean';
  const isMinute = value => Number.isInteger(value) && value >= 0 && value < 1440;
  const isNames = value => Array.isArray(value) && value.every(name => typeof name === 'string');
  const notificationFields = {
    notificationsPaused: isFlag, notificationSoundEnabled: isFlag,
    notifyRequired: isFlag, notifyUrgent: isFlag, notifyFailure: isFlag,
    notifyUnresponsive: isFlag, notifyLongSuccess: isFlag, notifyTurnComplete: isFlag,
    longTaskSuccessThresholdSeconds: value => Number.isFinite(value) && value >= 0,
    dndEnabled: isFlag, dndStartMinutes: isMinute, dndEndMinutes: isMinute,
    mutedSourceIds: isNames, mutedProjectIds: isNames,
  };
  // The host refuses a stored value over 64 KiB; long mute lists are dropped first.
  const notificationStoreBytes = 32 * 1024;
  const droppedFirst = ['mutedProjectIds', 'mutedSourceIds'];
  function notificationFieldsOf(raw) {
    return Object.fromEntries(Object.entries(notificationFields)
      .filter(([name, valid]) => valid(raw?.[name]))
      .map(([name]) => [name, Array.isArray(raw[name]) ? [...raw[name]] : raw[name]]));
  }
  function rememberedNotifications(value) {
    if (!value || typeof value !== 'object' || Array.isArray(value)) return null;
    const malformed = Object.entries(notificationFields).some(([name, valid]) => name in value && !valid(value[name]));
    return malformed ? null : notificationFieldsOf(value);
  }
  function storableNotifications(fields) {
    let kept = fields, text = JSON.stringify(kept);
    for (const name of droppedFirst) {
      if (new TextEncoder().encode(text).length <= notificationStoreBytes) break;
      const { [name]: _, ...rest } = kept;
      kept = rest;
      text = JSON.stringify(kept);
    }
    return { kept, text };
  }
  // Remembers the last real companion notification settings, so a restarted page
  // that cannot read them yet does not configure the Hub with defaults.
  function notificationMemory(storage) {
    const stored = pluginValue(storage, 'notifications.settings');
    let remembered = null, queued = null;
    return {
      load() {
        return stored.load(value => {
          remembered = rememberedNotifications(value);
          queued = remembered && JSON.stringify(remembered);
        });
      },
      // A real snapshot wins and is remembered; otherwise the remembered fields, else defaults.
      settings(raw, known) {
        if (!known) return remembered ? notificationFieldsOf(remembered) : {};
        const { kept, text } = storableNotifications(notificationFieldsOf(raw));
        remembered = kept;
        if (text !== queued) {
          queued = text;
          stored.write(text).catch(() => { if (queued === text) queued = null; });
        }
        return raw;
      },
    };
  }
  const api = { order, labels, colors, groupModes, classify, jobs, select, sections, tallies, taskTree, status, preferences, notificationPreferences, activity, isStatusPhrase, listEmptyCopy, jump, tabIndicators, takeNotifications, groupingPreference, notificationMemory };
  root.NerveModel = api;
  if (typeof module !== 'undefined') module.exports = api;
})(globalThis);
