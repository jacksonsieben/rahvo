//! What happened to a transaction written by hand. The record is insert-only
//! (spec 01), so an edit voids a row and writes the one that replaces it, and
//! bringing one back writes it again: the rows tell the story.

use chrono::{DateTime, Utc};

/// One of the rows, oldest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    pub at: DateTime<Utc>,
    pub voided_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Written,
    Edited,
    Deleted,
    Restored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub kind: EventKind,
    pub at: DateTime<Utc>,
    /// Which of the rows it is about.
    pub row: usize,
}

/// The events behind `rows`, oldest first. An edit voids one row and writes the
/// next at the same moment; between a deletion and bringing it back, time passes.
pub fn events(rows: &[Written]) -> Vec<Event> {
    let mut events = Vec::new();
    for (row, written) in rows.iter().enumerate() {
        let before = row.checked_sub(1).and_then(|before| rows[before].voided_at);
        let kind = match before {
            _ if row == 0 => EventKind::Written,
            Some(voided) if voided < written.at => EventKind::Restored,
            _ => EventKind::Edited,
        };
        events.push(Event {
            kind,
            at: written.at,
            row,
        });
        let next = rows.get(row + 1).map(|next| next.at);
        if let Some(voided) = written.voided_at
            && next != Some(voided)
        {
            events.push(Event {
                kind: EventKind::Deleted,
                at: voided,
                row,
            });
        }
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use EventKind::{Deleted, Edited, Restored};

    fn at(hour: u32) -> DateTime<Utc> {
        format!("2026-12-18T{hour:02}:00:00Z").parse().unwrap()
    }

    fn row(written: u32, voided: Option<u32>) -> Written {
        Written {
            at: at(written),
            voided_at: voided.map(at),
        }
    }

    #[test]
    fn edits_deletions_and_returns_are_told_apart() {
        let rows = [row(9, Some(10)), row(10, Some(11)), row(12, Some(13))];
        let story: Vec<_> = events(&rows)
            .into_iter()
            .map(|event| (event.kind, event.at, event.row))
            .collect();
        assert_eq!(
            story,
            [
                (EventKind::Written, at(9), 0),
                (Edited, at(10), 1),
                (Deleted, at(11), 1),
                (Restored, at(12), 2),
                (Deleted, at(13), 2),
            ]
        );
    }

    #[test]
    fn one_that_was_only_written_has_one_event() {
        assert_eq!(events(&[row(9, None)]).len(), 1);
        assert!(events(&[]).is_empty());
    }
}
