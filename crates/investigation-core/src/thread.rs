//! The thread of a record: every current record of a case that a chain of
//! citations ties to it (bn-34a9).
//!
//! A case has no notion of a thread of its own, so a reader sees every record
//! of every line of inquiry at once and can pick up one about another trial.
//! A thread is found by walking links, in both directions, from a root:
//! the records the root cites (forward edges, [`dependency_edges`]) and the
//! records that cite it (reverse edges). Only current records of the case count.
//!
//! The walk **adds but does not expand from** a record that many threads
//! share, because expanding from it would merge unrelated threads:
//! - a source, and an artifact: two threads that read the same file stay
//!   apart. An artifact is followed forward to its source, so the source is in
//!   the thread, but nothing that cites the artifact is pulled in through it;
//! - a retrospective, which acknowledges many records at once;
//! - a question other than the root: a sub-question's parent, or a question
//!   several threads share, must not pull in sibling threads;
//! - the case record itself.
//!
//! The root always expands, whatever its kind.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    freshness::dependency_edges,
    identity::{Id, Kind},
    state::State,
};

/// The links among the current records of one case.
#[derive(Debug, Default)]
pub struct LinkIndex {
    kinds: BTreeMap<Id, Kind>,
    forward: BTreeMap<Id, BTreeSet<Id>>,
    reverse: BTreeMap<Id, BTreeSet<Id>>,
}

/// Records a walk adds without expanding from.
fn stops(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Source | Kind::Artifact | Kind::Retrospective | Kind::Question | Kind::Case
    )
}

impl LinkIndex {
    /// Index the current records of `case_id` and the records they cite.
    pub fn build(state: &State, case_id: Id) -> Self {
        let mut edges = Vec::new();
        let mut kinds = BTreeMap::new();
        for record in state.records() {
            if record.header.case_id != case_id {
                continue;
            }
            let id = record.header.id;
            kinds.insert(id, id.kind());
            for edge in dependency_edges(record).unwrap_or_default() {
                edges.push((id, edge.target.id));
            }
        }
        Self::from_edges(kinds, edges)
    }

    /// An index over `kinds` and `(citing, cited)` pairs; a pair naming a
    /// record not in `kinds` is dropped.
    pub fn from_edges(
        kinds: BTreeMap<Id, Kind>,
        edges: impl IntoIterator<Item = (Id, Id)>,
    ) -> Self {
        let mut index = Self {
            kinds,
            ..Self::default()
        };
        for (from, to) in edges {
            if from == to || !index.kinds.contains_key(&from) || !index.kinds.contains_key(&to) {
                continue;
            }
            index.forward.entry(from).or_default().insert(to);
            index.reverse.entry(to).or_default().insert(from);
        }
        index
    }

    /// Whether `id` is a current record of the case.
    pub fn contains(&self, id: Id) -> bool {
        self.kinds.contains_key(&id)
    }

    /// The current records of the case that cite `id`, in ID order.
    pub fn cited_by(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        self.reverse.get(&id).into_iter().flatten().copied()
    }

    /// The thread of `root`: the root and every record the walk reaches.
    /// Empty when `root` is not a current record of the case.
    pub fn thread(&self, root: Id) -> BTreeSet<Id> {
        let mut seen = BTreeSet::new();
        if !self.contains(root) {
            return seen;
        }
        seen.insert(root);
        let mut queue = vec![root];
        while let Some(id) = queue.pop() {
            let forward = self.forward.get(&id).into_iter().flatten();
            // An artifact is only followed forward, to its source.
            let reverse = (id == root || id.kind() != Kind::Artifact)
                .then(|| self.reverse.get(&id))
                .flatten()
                .into_iter()
                .flatten();
            for next in forward.chain(reverse) {
                // An artifact is queued to follow it on to its source.
                let follow = !stops(next.kind()) || next.kind() == Kind::Artifact;
                if seen.insert(*next) && follow {
                    queue.push(*next);
                }
            }
        }
        seen
    }

    /// Whether `id` is tied to some record other than a source, an artifact
    /// or the case record. An observation nothing cites and that cites nothing
    /// but its file is in no thread.
    pub fn is_linked(&self, id: Id) -> bool {
        let tied = |ids: Option<&BTreeSet<Id>>| {
            ids.into_iter()
                .flatten()
                .any(|other| !matches!(other.kind(), Kind::Source | Kind::Artifact | Kind::Case))
        };
        tied(self.forward.get(&id)) || tied(self.reverse.get(&id))
    }
}

/// The thread of `root` among the current records of `case_id`.
pub fn thread(state: &State, case_id: Id, root: Id) -> BTreeSet<Id> {
    LinkIndex::build(state, case_id).thread(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::numbered;

    struct Graph {
        kinds: BTreeMap<Id, Kind>,
        edges: Vec<(Id, Id)>,
        next: u64,
    }

    impl Graph {
        fn new() -> Self {
            Self {
                kinds: BTreeMap::new(),
                edges: Vec::new(),
                next: 1,
            }
        }
        fn add(&mut self, kind: Kind) -> Id {
            let id = numbered(kind, self.next).unwrap();
            self.next += 1;
            self.kinds.insert(id, kind);
            id
        }
        fn cites(&mut self, from: Id, to: Id) {
            self.edges.push((from, to));
        }
        fn index(&self) -> LinkIndex {
            LinkIndex::from_edges(self.kinds.clone(), self.edges.clone())
        }
    }

    #[test]
    fn cited_by_lists_the_records_that_cite_one() {
        let mut g = Graph::new();
        let observation = g.add(Kind::Observation);
        let (a, b) = (g.add(Kind::Review), g.add(Kind::Review));
        let lone = g.add(Kind::Observation);
        g.cites(b, observation);
        g.cites(a, observation);
        g.cites(a, observation);
        g.cites(observation, observation);
        g.edges.push((a, numbered(Kind::Review, 99).unwrap()));
        let index = g.index();
        assert_eq!(index.cited_by(observation).collect::<Vec<_>>(), vec![a, b]);
        assert_eq!(index.cited_by(lone).count(), 0);
        assert_eq!(index.cited_by(a).count(), 0);
    }

    #[test]
    fn links_are_walked_in_both_directions() {
        let mut g = Graph::new();
        let question = g.add(Kind::Question);
        let hypothesis = g.add(Kind::Hypothesis);
        let observation = g.add(Kind::Observation);
        let assessment = g.add(Kind::Assessment);
        let conclusion = g.add(Kind::Conclusion);
        g.cites(hypothesis, question);
        g.cites(assessment, hypothesis);
        g.cites(assessment, observation);
        g.cites(conclusion, assessment);
        let thread = g.index().thread(question);
        assert_eq!(
            thread,
            BTreeSet::from([question, hypothesis, observation, assessment, conclusion])
        );
        assert_eq!(g.index().thread(observation), thread);
    }

    #[test]
    fn two_threads_sharing_a_source_stay_separate() {
        let mut g = Graph::new();
        let (q1, q2) = (g.add(Kind::Question), g.add(Kind::Question));
        let (o1, o2) = (g.add(Kind::Observation), g.add(Kind::Observation));
        let artifact = g.add(Kind::Artifact);
        let source = g.add(Kind::Source);
        g.cites(o1, q1);
        g.cites(o2, q2);
        g.cites(o1, artifact);
        g.cites(o2, artifact);
        g.cites(artifact, source);
        let one = g.index().thread(q1);
        assert_eq!(one, BTreeSet::from([q1, o1, artifact, source]));
        assert!(!one.contains(&o2));
        let two = g.index().thread(q2);
        assert_eq!(two, BTreeSet::from([q2, o2, artifact, source]));
    }

    #[test]
    fn a_retrospective_citing_both_does_not_merge_them() {
        let mut g = Graph::new();
        let (q1, q2) = (g.add(Kind::Question), g.add(Kind::Question));
        let (c1, c2) = (g.add(Kind::Conclusion), g.add(Kind::Conclusion));
        let retro = g.add(Kind::Retrospective);
        g.cites(c1, q1);
        g.cites(c2, q2);
        g.cites(retro, c1);
        g.cites(retro, c2);
        let one = g.index().thread(q1);
        assert_eq!(one, BTreeSet::from([q1, c1, retro]));
        assert!(!one.contains(&c2));
    }

    #[test]
    fn a_sub_question_does_not_pull_its_sibling() {
        let mut g = Graph::new();
        let parent = g.add(Kind::Question);
        let (a, b) = (g.add(Kind::Question), g.add(Kind::Question));
        let (oa, ob) = (g.add(Kind::Observation), g.add(Kind::Observation));
        g.cites(a, parent);
        g.cites(b, parent);
        g.cites(oa, a);
        g.cites(ob, b);
        let thread = g.index().thread(a);
        assert_eq!(thread, BTreeSet::from([a, parent, oa]));
        // A thread rooted at the parent reaches both children but not their records.
        assert_eq!(g.index().thread(parent), BTreeSet::from([parent, a, b]));
    }

    #[test]
    fn an_unknown_root_has_no_thread_and_unlinked_records_are_found() {
        let mut g = Graph::new();
        let artifact = g.add(Kind::Artifact);
        let lone = g.add(Kind::Observation);
        let cited = g.add(Kind::Observation);
        let assessment = g.add(Kind::Assessment);
        g.cites(lone, artifact);
        g.cites(cited, artifact);
        g.cites(assessment, cited);
        let index = g.index();
        assert!(!index.is_linked(lone));
        assert!(index.is_linked(cited));
        let missing = numbered(Kind::Question, 99).unwrap();
        assert!(index.thread(missing).is_empty());
    }
}
