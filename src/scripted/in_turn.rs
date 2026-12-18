//! Answers given in turn: the first call takes the first answer, each later call the next one, and the last one
//! repeats.

use crate::scripted::{Calls, answer::encoded::EncodedAnswer, calls::CallCount};

/// Answers given in turn, the last one repeating, and the count of the calls that took them.
#[derive(Debug)]
pub(in crate::scripted) struct InTurn {
    /// The answer of the first call.
    first: EncodedAnswer,
    /// The answers of the following calls, in turn; the last one repeats.
    then: Vec<EncodedAnswer>,
    /// The calls taken.
    taken: CallCount,
}

impl InTurn {
    /// `first`, then `then` in turn, none taken yet.
    pub(in crate::scripted) fn new(first: EncodedAnswer, then: Vec<EncodedAnswer>) -> InTurn {
        InTurn {
            first,
            then,
            taken: CallCount::default(),
        }
    }

    /// The answer of the next call when `calls` leaves one, which it takes.
    pub(in crate::scripted) fn take(&self, calls: Calls) -> Option<&EncodedAnswer> {
        self.taken.reserve(calls).map(|call| self.answer(call))
    }

    /// The calls taken.
    pub(in crate::scripted) fn taken(&self) -> u64 {
        self.taken.taken()
    }

    /// The answer of call `call`, the first being 0: the answers in turn, the last one repeating.
    fn answer(&self, call: u64) -> &EncodedAnswer {
        match call.checked_sub(1) {
            None => &self.first,
            Some(later) => usize::try_from(later)
                .ok()
                .and_then(|later| self.then.get(later))
                .or_else(|| self.then.last())
                .unwrap_or(&self.first),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::scripted::{Calls, answer::encoded::EncodedAnswer, in_turn::InTurn};
    use http::StatusCode;
    use pretty_assertions::assert_eq;

    fn statuses(answers: &InTurn, calls: Calls, count: usize) -> Vec<Option<StatusCode>> {
        (0..count).map(|_| answers.take(calls).map(EncodedAnswer::status)).collect()
    }

    #[test]
    fn the_answers_are_taken_in_turn_and_the_last_one_repeats() {
        let answers = InTurn::new(
            EncodedAnswer::empty(StatusCode::OK),
            vec![EncodedAnswer::empty(StatusCode::NOT_FOUND), EncodedAnswer::empty(StatusCode::GONE)],
        );
        assert_eq!(
            statuses(&answers, Calls::Any, 5),
            [
                Some(StatusCode::OK),
                Some(StatusCode::NOT_FOUND),
                Some(StatusCode::GONE),
                Some(StatusCode::GONE),
                Some(StatusCode::GONE)
            ]
        );
        assert_eq!(answers.taken(), 5);
    }

    #[test]
    fn a_single_answer_repeats() {
        let answers = InTurn::new(EncodedAnswer::empty(StatusCode::OK), Vec::new());
        assert_eq!(statuses(&answers, Calls::AtLeastOnce, 3), [Some(StatusCode::OK); 3]);
    }

    #[test]
    fn no_answer_is_taken_once_the_calls_are_used_up() {
        let answers = InTurn::new(EncodedAnswer::empty(StatusCode::OK), Vec::new());
        assert_eq!(statuses(&answers, Calls::Exactly(1), 2), [Some(StatusCode::OK), None]);
        assert_eq!(answers.taken(), 1);
    }
}
