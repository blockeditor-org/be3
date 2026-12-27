//! `be3:root/reports`, served to the root that shows a person's reports (`Root::showing_reports`):
//! what the host has it show, and what it asked.

use be_wasm_ops::{Connection, OpError, OpId, Reply};
use be_wasm_root_api::{ReportPicture, Reporting, SavedReports, reports::embed::Call};

#[derive(Default)]
pub(crate) struct Reports {
    reporting: Reporting,
    /// The `reporting` calls waiting for one it has not seen.
    watchers: Vec<Reply<Reporting>>,
    /// The `picture` calls, by the report each asks of.
    pictures: Vec<(u64, Reply<Option<ReportPicture>>)>,
    saving: Vec<Reply<Result<Option<SavedReports>, String>>>,
    asked: Vec<AskedOfReports>,
}

/// What a root asked of the reports it shows (`Root::take_asked_of_reports`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskedOfReports {
    /// `reports.picture`, answered with `Root::answer_picture`.
    Picture(u64),
    /// `reports.mark`.
    Mark,
    /// `reports.open`.
    Open(bool),
    /// `reports.write`.
    Write { report: u64, text: String },
    /// `reports.delete`.
    Delete(Vec<u64>),
    /// `reports.restore`.
    Restore(u64),
    /// `reports.save`, answered with `Root::answer_saved`.
    Save(Vec<u64>),
    /// `reports.close`.
    Close,
}

impl Reports {
    pub(crate) fn call(&mut self, call: Call, connection: &mut Connection) {
        let (asked, reply) = match call {
            Call::Reporting { seen, reply } => {
                self.watchers.push(reply);
                if seen != self.reporting.generation {
                    self.answer(connection);
                }
                return;
            }
            Call::Picture { report, reply } => {
                self.asked.push(AskedOfReports::Picture(report));
                self.pictures.push((report, reply));
                return;
            }
            Call::Save { reports, reply } => {
                self.asked.push(AskedOfReports::Save(reports));
                self.saving.push(reply);
                return;
            }
            Call::Mark { reply } => (AskedOfReports::Mark, reply),
            Call::Open { open, reply } => (AskedOfReports::Open(open), reply),
            Call::Write {
                report,
                text,
                reply,
            } => (AskedOfReports::Write { report, text }, reply),
            Call::Delete { reports, reply } => (AskedOfReports::Delete(reports), reply),
            Call::Restore { report, reply } => (AskedOfReports::Restore(report), reply),
            Call::Close { reply } => (AskedOfReports::Close, reply),
        };
        self.asked.push(asked);
        reply.send(connection, &());
    }

    /// Has the root show `reporting`, and answers whether it waited for it.
    pub(crate) fn show(&mut self, reporting: Reporting, connection: &mut Connection) -> bool {
        self.reporting = Reporting {
            generation: self.reporting.generation + 1,
            ..reporting
        };
        self.answer(connection)
    }

    fn answer(&mut self, connection: &mut Connection) -> bool {
        let waited = !self.watchers.is_empty();
        for reply in std::mem::take(&mut self.watchers) {
            reply.send(connection, &self.reporting);
        }
        waited
    }

    pub(crate) fn answer_picture(
        &mut self,
        report: u64,
        picture: &Option<ReportPicture>,
        connection: &mut Connection,
    ) {
        for (_, reply) in self.pictures.extract_if(.., |(of, _)| *of == report) {
            reply.send(connection, picture);
        }
    }

    pub(crate) fn answer_saved(
        &mut self,
        saved: &Result<Option<SavedReports>, String>,
        connection: &mut Connection,
    ) {
        for reply in self.saving.drain(..) {
            reply.send(connection, saved);
        }
    }

    pub(crate) fn canceled(&mut self, op: OpId, connection: &mut Connection) -> bool {
        if let Some(at) = self.watchers.iter().position(|reply| reply.op() == op) {
            self.watchers.remove(at).fail(connection, OpError::Canceled);
        } else if let Some(at) = self.pictures.iter().position(|(_, reply)| reply.op() == op) {
            let (_, reply) = self.pictures.remove(at);
            reply.fail(connection, OpError::Canceled);
        } else if let Some(at) = self.saving.iter().position(|reply| reply.op() == op) {
            self.saving.remove(at).fail(connection, OpError::Canceled);
        } else {
            return false;
        }
        true
    }

    pub(crate) fn take_asked(&mut self) -> Vec<AskedOfReports> {
        std::mem::take(&mut self.asked)
    }
}
