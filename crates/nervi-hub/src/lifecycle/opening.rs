//! Open on another surface's behalf.
//!
//! A surface that cannot reach a job's place — a sandboxed app brings forward
//! only its own tabs — asks the hub (`POST /v1/focus`), and the hub hands the
//! request to every connection that opens jobs for others (`opens=true` on
//! its stream). Each carries it out with its own Open and answers
//! (`POST /v1/focus/result`); the first that got there settles it, and it
//! fails once every one has said no. Nothing is replayed: a request nobody
//! answers in time did not open.
use std::collections::HashMap;

use serde_json::{Value, json};
use tokio::sync::oneshot;

#[derive(Default)]
pub(super) struct Openings {
    next: u64,
    /// Requests the next published frame carries, one per opener connection.
    outbox: Vec<Value>,
    waiting: HashMap<u64, Waiting>,
}

struct Waiting {
    unanswered: usize,
    reply: oneshot::Sender<bool>,
}

impl Openings {
    /// Ask `connections` to open `job_id`; the receiver hears whether one did.
    pub(super) fn ask(
        &mut self,
        job_id: &str,
        connections: &[u64],
    ) -> (u64, oneshot::Receiver<bool>) {
        self.next += 1;
        let id = self.next;
        self.outbox.extend(
            connections
                .iter()
                .map(|connection| json!({"id":id,"jobId":job_id,"connectionId":connection})),
        );
        let (reply, answer) = oneshot::channel();
        self.waiting.insert(
            id,
            Waiting {
                unanswered: connections.len(),
                reply,
            },
        );
        (id, answer)
    }

    /// One opener's word on request `id`.
    pub(super) fn answer(&mut self, id: u64, opened: bool) {
        let Some(waiting) = self.waiting.get_mut(&id) else {
            return;
        };
        waiting.unanswered = waiting.unanswered.saturating_sub(1);
        if (opened || waiting.unanswered == 0)
            && let Some(waiting) = self.waiting.remove(&id)
        {
            let _ = waiting.reply.send(opened);
        }
    }

    /// The asker stopped waiting for `id`.
    pub(super) fn forget(&mut self, id: u64) {
        self.waiting.remove(&id);
    }

    pub(super) fn take(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.outbox)
    }
}

#[cfg(test)]
mod tests {
    use super::Openings;

    #[test]
    fn the_first_opener_that_got_there_settles_it() {
        let mut openings = Openings::default();
        let (id, mut answer) = openings.ask("claude:a", &[3, 7]);
        assert_eq!(openings.take().len(), 2);
        assert!(openings.take().is_empty(), "a request goes out once");
        openings.answer(id, true);
        assert_eq!(answer.try_recv(), Ok(true));
        openings.answer(id, false);
    }

    #[test]
    fn it_fails_only_once_every_opener_said_no() {
        let mut openings = Openings::default();
        let (id, mut answer) = openings.ask("claude:a", &[3, 7]);
        openings.answer(id, false);
        assert!(answer.try_recv().is_err(), "one opener is still trying");
        openings.answer(id, false);
        assert_eq!(answer.try_recv(), Ok(false));
    }
}
