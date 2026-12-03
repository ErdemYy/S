//! Condition evaluation with three-valued (Kleene) logic. A value that is unavailable or stale is **Unknown** —
//! never 0, false or an empty string. `IsAvailable` / `IsUnavailable` are the only tests that look at availability
//! itself. No expression language, no code: the tree is a closed, typed data structure.
use crate::model::*;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum FactVal {
    Num(f64),
    Bool(bool),
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactState {
    Available,
    /// last value is older than the source's interval allows
    Stale,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    pub value: Option<FactVal>,
    pub state: FactState,
    /// e.g. `system:cache`, `projects:git`, `clock`, `focus:ui`
    pub source: &'static str,
}

impl Fact {
    pub fn ok(v: FactVal, source: &'static str) -> Fact {
        Fact {
            value: Some(v),
            state: FactState::Available,
            source,
        }
    }
    pub fn none(state: FactState, source: &'static str) -> Fact {
        Fact {
            value: None,
            state,
            source,
        }
    }
}

pub type FactKey = (Field, Option<String>);

#[derive(Debug, Clone, Default)]
pub struct Facts(pub HashMap<FactKey, Fact>);

impl Facts {
    pub fn get(&self, f: Field, s: &Option<String>) -> Option<&Fact> {
        self.0.get(&(f, s.clone()))
    }
}

/// Every (field, subject) pair an expression reads.
pub fn needed(e: &Expr, out: &mut Vec<FactKey>) {
    match e {
        Expr::And { items } | Expr::Or { items } => items.iter().for_each(|x| needed(x, out)),
        Expr::Not { item } => needed(item, out),
        Expr::Test { field, subject, .. } => {
            let k = (*field, subject.clone());
            if !out.contains(&k) {
                out.push(k);
            }
        }
    }
}

fn not(t: Tri) -> Tri {
    match t {
        Tri::True => Tri::False,
        Tri::False => Tri::True,
        Tri::Unknown => Tri::Unknown,
    }
}

pub fn eval(e: &Expr, f: &Facts) -> Tri {
    match e {
        Expr::And { items } => {
            let mut unknown = false;
            for x in items {
                match eval(x, f) {
                    Tri::False => return Tri::False,
                    Tri::Unknown => unknown = true,
                    Tri::True => {}
                }
            }
            if unknown { Tri::Unknown } else { Tri::True }
        }
        Expr::Or { items } => {
            let mut unknown = false;
            for x in items {
                match eval(x, f) {
                    Tri::True => return Tri::True,
                    Tri::Unknown => unknown = true,
                    Tri::False => {}
                }
            }
            if unknown { Tri::Unknown } else { Tri::False }
        }
        Expr::Not { item } => not(eval(item, f)),
        Expr::Test {
            field,
            cmp,
            subject,
        } => test(f.get(*field, subject), cmp),
    }
}

fn tri(b: bool) -> Tri {
    if b { Tri::True } else { Tri::False }
}

fn test(fact: Option<&Fact>, cmp: &Cmp) -> Tri {
    let available = fact.is_some_and(|x| x.state == FactState::Available && x.value.is_some());
    match cmp {
        Cmp::IsAvailable => return tri(available),
        Cmp::IsUnavailable => return tri(!available),
        _ => {}
    }
    if !available {
        return Tri::Unknown;
    }
    let v = fact.and_then(|x| x.value.as_ref()).expect("available");
    let fold = |s: &str| s.to_lowercase();
    match (cmp, v) {
        (Cmp::Gt { value }, FactVal::Num(x)) => tri(x > value),
        (Cmp::Lt { value }, FactVal::Num(x)) => tri(x < value),
        (Cmp::Between { lo, hi }, FactVal::Num(x)) => tri(*x >= *lo && *x <= *hi),
        (Cmp::Contains { text }, FactVal::Text(x)) => tri(fold(x).contains(&fold(text))),
        (Cmp::Eq { value }, _) | (Cmp::Ne { value }, _) => {
            let eq = match (value, v) {
                (Val::Num(a), FactVal::Num(b)) => Some((a - b).abs() < 1e-9),
                (Val::Bool(a), FactVal::Bool(b)) => Some(a == b),
                (Val::Text(a), FactVal::Text(b)) => Some(fold(a) == fold(b)),
                _ => None,
            };
            match eq {
                Some(e) => tri(if matches!(cmp, Cmp::Eq { .. }) { e } else { !e }),
                // a type mismatch is refused by validation; at runtime it decides nothing
                None => Tri::Unknown,
            }
        }
        _ => Tri::Unknown,
    }
}
