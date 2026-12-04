//! Asking Python for the heap view and the object inspector.
//!
//! Python answers while it is idle and while it waits at a debug state. There it takes one message
//! at a time, so a step command given while an answer is outstanding is held until that arrives.

use leptos::prelude::*;
use thonny_app::inspector::History;
use thonny_app::{LayoutClass, PanelId, RuntimeStatus};
use thonny_protocol::{Command, Inspection, ObjectInfo};

use crate::ide::Ide;

/// What the object inspector shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inspected {
    pub history: History,
    /// The attributes are shown instead of the content.
    pub attributes: bool,
    /// The answer for the current object, once it is there.
    pub object: Option<ObjectInfo>,
    /// No variable leads to the current object any more.
    pub missing: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Asking {
    #[default]
    No,
    Waiting,
    /// Something changed since the question was asked.
    AskAgain,
}

impl Ide {
    /// Shows an object in the inspector, which is opened for it.
    pub fn inspect(self, id: u64) {
        if !self.settings.with_untracked(|settings| settings.show_inspector) {
            self.settings.update(|settings| settings.show_inspector = true);
        }
        if self.layout.get_untracked() == LayoutClass::Narrow {
            self.tab.set(PanelId::Inspector);
        }
        self.turn_to(|history| history.open(id));
    }

    pub fn inspect_back(self) {
        self.turn_to(History::back);
    }

    pub fn inspect_forward(self) {
        self.turn_to(History::forward);
    }

    fn turn_to(self, go: impl FnOnce(&mut History)) {
        self.inspected.update(|view| {
            go(&mut view.history);
            view.object = None;
            view.missing = false;
        });
        self.refresh_inspection();
    }

    pub fn show_attributes(self, attributes: bool) {
        self.inspected.update(|view| view.attributes = attributes);
        self.refresh_inspection();
    }

    /// Nothing of an earlier program can be asked about.
    pub fn forget_inspection(self) {
        self.inspected.update(|view| *view = Inspected { attributes: view.attributes, ..Inspected::default() });
        self.heap.set(None);
    }

    /// Asks for what the heap view and the inspector show, if Python can answer now.
    pub fn refresh_inspection(self) {
        let (heap, inspector) = self.settings.with_untracked(|settings| (settings.show_heap, settings.show_inspector));
        let (object, attributes) = self.inspected.with_untracked(|view| (view.history.current(), view.attributes));
        let object = object.filter(|_| inspector);
        if object.is_none() && !heap {
            return;
        }
        if self.asking.get_value() != Asking::No {
            self.asking.set_value(Asking::AskAgain);
            return;
        }
        let command = Command::Inspect { object, attributes, heap };
        match self.status.get_untracked() {
            RuntimeStatus::Idle => self.send(&command),
            RuntimeStatus::Debugging if self.waits_at_a_state() => self.answer(&command),
            _ => return,
        }
        self.asking.set_value(Asking::Waiting);
    }

    pub fn take_inspection(self, inspection: Inspection) {
        let again = self.asking.get_value() == Asking::AskAgain;
        self.asking.set_value(Asking::No);
        if let Some(heap) = inspection.heap {
            self.heap.set(Some(heap));
        }
        if inspection.object_id.is_some() {
            self.inspected.update(|view| {
                if view.history.current() == inspection.object_id {
                    view.missing = inspection.object.is_none();
                    view.object = inspection.object.map(|object| *object);
                }
            });
        }
        // A step given meanwhile comes first; the state it ends in is asked about anyway.
        if let Some(command) = self.held.try_update_value(Option::take).flatten() {
            self.answer(&command);
        } else if again {
            self.refresh_inspection();
        }
    }

    /// Python will not answer any more: it was replaced or has failed.
    pub fn drop_questions(self) {
        self.asking.set_value(Asking::No);
        self.held.set_value(None);
    }
}
