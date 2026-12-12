//! What the update window shows: the question that is open and, after Yes, how far the install is.
//!
//! Original: `UpdateMessageWindow`. Ported from: `$TS update-host.ts` (`UpdateQuestion`): the same four fields, built here
//! from the state instead of an event.

use crate::model::UpdateInfo;
use crate::state::UpdateState;

/// The open question (`$TS UpdateQuestion`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateView {
    /// The offered update.
    pub info: UpdateInfo,
    /// The first question of the session.
    pub first: bool,
    /// A portable build downloads nothing: the question says "download it" and Yes opens the page.
    pub portable: bool,
    /// Download progress 0-100 once Yes was answered on an installer build; `None` while the question waits.
    pub progress: Option<u8>,
}

/// The view of the open question; `None` when nothing is asked (the flow ended or never started).
pub fn view_of(state: &UpdateState) -> Option<UpdateView> {
    // Without a question there is nothing to show
    let question = state.question.as_ref()?;
    Some(UpdateView {
        info: question.info.clone(),
        first: question.first,
        portable: state.portable,
        progress: state.progress,
    })
}
