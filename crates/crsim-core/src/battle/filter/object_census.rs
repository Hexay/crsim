//! The objects a filter counts (as the world lists them), with the asker's team and row name.

use super::filter_subject::Subject;

#[derive(Clone)]
pub struct ObjectCensus<'a> {
    pub objects: Vec<Subject<'a>>,
    pub team: i32,
    pub row_name: String,
}

impl<'a> ObjectCensus<'a> {
    pub fn new(objects: Vec<Subject<'a>>, team: i32, row_name: String) -> Self {
        ObjectCensus { objects, team, row_name }
    }
}
