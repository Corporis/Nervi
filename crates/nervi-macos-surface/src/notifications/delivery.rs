//! Raising what the hub routed here, and telling it how each one ended.
//!
//! CLAUDE.md invariant 7: the hub decides. This surface keeps no dedup, no
//! window and no lease check; it raises every notification it drains, once,
//! and reports every id exactly once — from the OS completion handler, or as
//! undelivered if that handler is dropped without being called.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use nervi_surface_core::frame::HubNotification;

/// One OS banner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Banner {
    /// The hub's notification id, also the OS request's identifier.
    pub(crate) id: String,
    pub(crate) job_id: String,
    pub(crate) title: String,
    /// Never empty: a notification without a body repeats its title.
    pub(crate) body: String,
    pub(crate) sound: bool,
}

impl From<HubNotification> for Banner {
    fn from(event: HubNotification) -> Self {
        let body = if event.body.trim().is_empty() {
            event.title.clone()
        } else {
            event.body
        };
        Self {
            id: event.id,
            job_id: event.job_id,
            title: event.title,
            body,
            sound: event.sound,
        }
    }
}

/// How a result reaches the hub: `(id, delivered)`.
pub(crate) type Report = Arc<dyn Fn(String, bool) + Send + Sync>;

/// The one report a banner owes the hub. The first [`Self::finish`] sends
/// it; a completion dropped unfinished sends "not delivered".
pub(crate) struct Completion {
    id: String,
    report: Report,
    sent: AtomicBool,
}

impl Completion {
    fn new(id: String, report: Report) -> Arc<Self> {
        Arc::new(Self {
            id,
            report,
            sent: AtomicBool::new(false),
        })
    }

    pub(crate) fn finish(&self, delivered: bool) {
        if !self.sent.swap(true, Ordering::AcqRel) {
            (self.report)(self.id.clone(), delivered);
        }
    }
}

impl Drop for Completion {
    fn drop(&mut self) {
        self.finish(false);
    }
}

/// Where banners go: the user notification center, or a test's notebook.
pub(crate) trait Center {
    /// Ask the OS to show `banner`; call `done.finish` with the result.
    fn add(&self, banner: Banner, done: Arc<Completion>);
}

/// Raise each drained notification once and owe the hub one result for each.
pub(crate) fn deliver(drained: Vec<HubNotification>, center: &dyn Center, report: &Report) {
    for event in drained {
        let banner = Banner::from(event);
        let done = Completion::new(banner.id.clone(), Arc::clone(report));
        center.add(banner, done);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    fn event(id: &str, body: &str) -> HubNotification {
        serde_json::from_value(serde_json::json!({
            "id": id, "target": "client-1", "jobId": format!("job-{id}"),
            "title": "Needs you", "body": body, "level": "required", "sound": true
        }))
        .unwrap()
    }

    /// Records what was raised; `calls` is how often it calls the handler.
    struct FakeCenter {
        raised: Mutex<Vec<Banner>>,
        calls: usize,
        delivered: bool,
    }

    impl FakeCenter {
        fn new(calls: usize, delivered: bool) -> Self {
            Self {
                raised: Mutex::default(),
                calls,
                delivered,
            }
        }
    }

    impl Center for FakeCenter {
        fn add(&self, banner: Banner, done: Arc<Completion>) {
            self.raised.lock().unwrap().push(banner);
            for _ in 0..self.calls {
                done.finish(self.delivered);
            }
        }
    }

    /// Every `(id, delivered)` the hub was told, in order.
    type Results = Arc<Mutex<Vec<(String, bool)>>>;

    fn recorder() -> (Report, Results) {
        let results = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&results);
        let report: Report =
            Arc::new(move |id, delivered| sink.lock().unwrap().push((id, delivered)));
        (report, results)
    }

    #[test]
    fn every_drained_notification_is_raised_and_reported_once() {
        let center = FakeCenter::new(2, true);
        let (report, results) = recorder();
        deliver(
            vec![event("n1", "Build failed"), event("n2", "")],
            &center,
            &report,
        );
        let raised = center.raised.lock().unwrap();
        assert_eq!(raised.len(), 2);
        assert_eq!(raised[0].id, "n1");
        assert_eq!(raised[0].job_id, "job-n1");
        assert_eq!(
            raised[1].body, "Needs you",
            "an empty body repeats the title"
        );
        assert_eq!(
            *results.lock().unwrap(),
            [("n1".into(), true), ("n2".into(), true)]
        );
    }

    #[test]
    fn a_failed_add_reports_not_delivered() {
        let center = FakeCenter::new(1, false);
        let (report, results) = recorder();
        deliver(vec![event("n1", "x")], &center, &report);
        assert_eq!(*results.lock().unwrap(), [("n1".into(), false)]);
    }

    #[test]
    fn a_handler_the_os_never_calls_still_reports_once() {
        let center = FakeCenter::new(0, true);
        let (report, results) = recorder();
        deliver(vec![event("n1", "x")], &center, &report);
        assert_eq!(*results.lock().unwrap(), [("n1".into(), false)]);
    }

    #[test]
    fn nothing_drained_raises_and_reports_nothing() {
        let center = FakeCenter::new(1, true);
        let (report, results) = recorder();
        deliver(Vec::new(), &center, &report);
        assert!(center.raised.lock().unwrap().is_empty());
        assert!(results.lock().unwrap().is_empty());
    }
}
