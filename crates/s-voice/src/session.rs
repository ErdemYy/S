//! The single-session voice state machine. Every session has an id; anything that arrives for an id that is no
//! longer current (a transcript after Cancel, a reply after a new session started) is refused, so a stale result
//! can never reach the Assistant.
use crate::model::{Origin, VoiceState};
use serde::Serialize;
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// voice is off
    Disabled,
    /// another session is in progress
    Busy,
    /// the id is not the current session (cancelled or replaced)
    Stale,
    /// the step is not allowed from the current state
    Illegal,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub state: VoiceState,
    /// current session id (0 = none yet)
    pub session: u32,
    pub origin: Option<Origin>,
    /// conversation turn of the current session (1 = first utterance)
    pub turn: u32,
}

pub struct Machine {
    state: VoiceState,
    next: u32,
    current: u32,
    origin: Option<Origin>,
    turn: u32,
}

fn legal(from: VoiceState, to: VoiceState) -> bool {
    use VoiceState::*;
    if to == Disabled {
        return true;
    }
    match from {
        Disabled => to == Ready,
        Ready | Completed | Cancelled | Error => matches!(to, Ready | WaitingForWakeWord),
        WaitingForWakeWord => matches!(to, Ready),
        Listening => matches!(to, ProcessingSpeech | Cancelled | Error),
        ProcessingSpeech => matches!(to, TranscriptReview | Thinking | Cancelled | Error),
        TranscriptReview => matches!(to, Thinking | Cancelled),
        Thinking => matches!(
            to,
            AwaitingApproval | Speaking | Completed | Cancelled | Error
        ),
        AwaitingApproval => matches!(to, Thinking | Completed | Cancelled),
        Speaking => matches!(to, Completed | Cancelled | Error),
    }
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine {
    pub fn new() -> Machine {
        Machine {
            state: VoiceState::Disabled,
            next: 1,
            current: 0,
            origin: None,
            turn: 0,
        }
    }

    pub fn state(&self) -> VoiceState {
        self.state
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            state: self.state,
            session: self.current,
            origin: self.origin,
            turn: self.turn,
        }
    }

    /// Voice on / off. Turning off ends any session (its results become stale).
    pub fn set_enabled(&mut self, on: bool, wake: bool) {
        if on {
            if self.state == VoiceState::Disabled {
                self.state = if wake {
                    VoiceState::WaitingForWakeWord
                } else {
                    VoiceState::Ready
                };
            }
        } else {
            self.state = VoiceState::Disabled;
            self.retire();
        }
    }

    /// Idle again after a session (or when the wake word is switched on / off).
    pub fn idle(&mut self, wake: bool) -> Result<(), Refusal> {
        if self.state == VoiceState::Disabled {
            return Err(Refusal::Disabled);
        }
        if self.state.busy() {
            return Err(Refusal::Busy);
        }
        self.state = if wake {
            VoiceState::WaitingForWakeWord
        } else {
            VoiceState::Ready
        };
        Ok(())
    }

    /// Start listening: a new session id. Only one session at a time.
    pub fn begin(&mut self, origin: Origin) -> Result<u32, Refusal> {
        if self.state == VoiceState::Disabled {
            return Err(Refusal::Disabled);
        }
        if self.state.busy() {
            return Err(Refusal::Busy);
        }
        let id = self.next;
        self.next = self.next.wrapping_add(1).max(1);
        self.current = id;
        self.origin = Some(origin);
        self.turn = 1;
        self.state = VoiceState::Listening;
        Ok(id)
    }

    /// Conversation mode: the same session listens again after a reply (bounded by the caller's turn limit).
    pub fn listen_again(&mut self, id: u32, max_turns: u32) -> Result<u32, Refusal> {
        if self.state == VoiceState::Disabled {
            return Err(Refusal::Disabled);
        }
        // a completed turn of the same session may continue; a cancelled one never does
        if id == 0 || id != self.current {
            return Err(Refusal::Stale);
        }
        if !matches!(self.state, VoiceState::Speaking | VoiceState::Completed) {
            return Err(Refusal::Illegal);
        }
        if self.turn >= max_turns {
            return Err(Refusal::Illegal);
        }
        self.turn += 1;
        self.state = VoiceState::Listening;
        // a follow-up turn is visibly part of the conversation (not a fresh button press)
        self.origin = Some(Origin::Conversation);
        Ok(self.turn)
    }

    /// Move the current session forward. Refused for a stale id or an illegal step.
    pub fn advance(&mut self, id: u32, to: VoiceState) -> Result<(), Refusal> {
        self.check(id)?;
        if !self.state.busy() || !legal(self.state, to) || to == VoiceState::Disabled {
            return Err(Refusal::Illegal);
        }
        self.state = to;
        if to.terminal() {
            self.retire_keep_state();
        }
        Ok(())
    }

    /// Cancel whatever runs (Esc, the cancel button, device loss). Every later result of that session is stale.
    pub fn cancel(&mut self) -> Option<u32> {
        if !self.state.busy() {
            return None;
        }
        let id = self.current;
        self.state = VoiceState::Cancelled;
        self.retire_keep_state();
        Some(id)
    }

    /// Is `id` the live session? (results for anything else are dropped)
    pub fn is_current(&self, id: u32) -> bool {
        id != 0 && id == self.current && self.state.busy()
    }

    fn check(&self, id: u32) -> Result<(), Refusal> {
        if self.state == VoiceState::Disabled {
            return Err(Refusal::Disabled);
        }
        if !self.is_current(id) {
            return Err(Refusal::Stale);
        }
        Ok(())
    }

    fn retire(&mut self) {
        self.current = 0;
        self.origin = None;
        self.turn = 0;
    }

    fn retire_keep_state(&mut self) {
        // the id stays visible in the snapshot for the UI, but nothing can act on it any more
        self.origin = None;
    }
}
