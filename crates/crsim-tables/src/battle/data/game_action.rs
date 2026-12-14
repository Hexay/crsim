//! One action row of the data: its name, class, ClassType and fields as the data writes them.

use serde_json::Value;

use crate::jnode::JNode;

pub struct GameAction {
    pub name: String,
    pub class_name: String,
    pub class_type: String,
    /// None where the data writes no `fields`, read as a MissingNode.
    fields: Option<Value>,
}

impl GameAction {
    pub fn new(
        name: String,
        class_name: String,
        class_type: String,
        fields: Option<Value>,
    ) -> Self {
        GameAction {
            name,
            class_name,
            class_type,
            fields,
        }
    }

    pub fn fields(&self) -> JNode<'_> {
        JNode(self.fields.as_ref())
    }
}
