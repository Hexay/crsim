//! What an observer hears of the world. Each of its ~190 calls becomes one recorded event: the
//! call's name and its arguments as the event log writes them (entities as refs, records and
//! beans as objects with sorted keys).

/// One argument as the event log renders it (two levels deep).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventValue {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    /// A BattleEntity, GridEntity or TargetView: `{"ref":id}`.
    Ref(i32),
    List(Vec<EventValue>),
    /// An object's fields; keys sorted.
    Obj(Vec<(&'static str, EventValue)>),
}

impl EventValue {
    pub fn int(value: i32) -> Self {
        EventValue::Int(i64::from(value))
    }

    /// An object from fields in any order, sorted by key.
    pub fn obj(mut fields: Vec<(&'static str, EventValue)>) -> Self {
        fields.sort_by(|a, b| a.0.cmp(b.0));
        EventValue::Obj(fields)
    }
}

/// One observer call: `{"e":name,"a":[args]}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldEvent {
    pub name: &'static str,
    pub args: Vec<EventValue>,
}
