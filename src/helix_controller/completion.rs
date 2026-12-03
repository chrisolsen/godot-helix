//! Keys on Godot's completion popup (`Ctrl-n`, `Ctrl-p`, `Ctrl-y`, `Ctrl-e`
//! by default, and any `[panel."editor.completion"]` bindings).
//!
//! The plugin resolves the key against the `editor.completion` overlay before
//! it reaches the controller; this runs what it found. Accepting a candidate
//! is Godot's own edit, which the engine picks up like any other typing.

use godot::classes::CodeEdit;
use godot::prelude::*;

use crate::actions::action::{ActionCtx, CompletionOps};
use crate::actions::outcome::Outcome;
use crate::actions::resolve::{self, CandidateTarget, Disposition, OverlayPlan};
use crate::bridge::code_edit_ext::CodeEditExt;
use crate::bridge::codec::usize_to_i32;

struct CompletionPort<'a> {
    editor: &'a mut Gd<CodeEdit>,
}

impl CompletionOps for CompletionPort<'_> {
    fn popup_visible(&self) -> bool {
        self.editor.completion_popup_open()
    }

    fn option_count(&self) -> i32 {
        usize_to_i32(self.editor.get_code_completion_options().len())
    }

    fn selected_index(&self) -> i32 {
        self.editor.get_code_completion_selected_index()
    }

    fn request(&mut self, force: bool) {
        self.editor.request_code_completion_ex().force(force).done();
    }

    fn select(&mut self, index: i32) {
        self.editor.set_code_completion_selected_index(index);
    }

    fn confirm(&mut self, replace: bool) {
        self.editor
            .confirm_code_completion_ex()
            .replace(replace)
            .done();
    }

    fn cancel(&mut self) {
        self.editor.cancel_code_completion();
    }
}

/// Run the popup bindings `plan` found for this key.
pub(super) fn dispatch_overlay(editor: &mut Gd<CodeEdit>, plan: &OverlayPlan) -> Disposition {
    if plan.candidates.is_empty() {
        return Disposition::Ignore;
    }
    let mut port = CompletionPort { editor };
    resolve::dispose(&plan.candidates, plan.is_echo, |candidate| {
        let CandidateTarget::Action(_, spec) = &candidate.target else {
            log::warn!("completion: <Shortcut> targets are not dispatched yet");
            return Outcome::Declined;
        };
        let mut cx = ActionCtx::new(None, candidate.params.clone()).with_completion(&mut port);
        let outcome = (spec.run)(&mut cx);
        log::trace!("completion: {} -> {outcome:?}", spec.id);
        outcome
    })
}
