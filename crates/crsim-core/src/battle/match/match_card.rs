//! What the match reads of a card: its cost, opening-hand columns, production stop, Mirror flags,
//! variant options and the rows it is played as in other forms.

use serde::Serialize;

use super::deck_shuffle::Card;
use super::spell_variant::SpellVariant;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "$class", rename = "MatchCard", rename_all = "camelCase")]
pub struct MatchCard {
    pub name: String,
    pub cost: i32,
    pub force_to_starting_hand: bool,
    pub omit_from_starting_hand: bool,
    pub elixir_production_stop_time_ms: i32,
    pub mirror: bool,
    pub variant: Option<SpellVariant>,
    pub mirror_uses_root_spell: bool,
    pub dark_elixir_cost: i32,
    pub form: i32,
    pub evolved_spells: Vec<MatchCard>,
}

impl MatchCard {
    /// The basic form: the card as it is.
    pub const BASIC_FORM: i32 = 0;

    /// The evolved form, which an evolution slot's card is played as once its count is reached.
    pub const EVO_FORM: i32 = 1;

    /// The hero form, which a hero slot's card is played as.
    pub const HERO_FORM: i32 = 2;

    /// A card in the basic form that lists no other form, which a Mirror repeats as itself.
    pub fn basic(
        name: String,
        cost: i32,
        force_to_starting_hand: bool,
        omit_from_starting_hand: bool,
        elixir_production_stop_time_ms: i32,
        mirror: bool,
        variant: Option<SpellVariant>,
    ) -> Self {
        MatchCard {
            name,
            cost,
            force_to_starting_hand,
            omit_from_starting_hand,
            elixir_production_stop_time_ms,
            mirror,
            variant,
            mirror_uses_root_spell: true,
            dark_elixir_cost: 0,
            form: Self::BASIC_FORM,
            evolved_spells: Vec::new(),
        }
    }

    // Native-derived.
    /// An empty deck slot (no `d` in the replay): it keeps its deck index but is never dealt.
    pub fn empty_slot() -> Self {
        Self::basic(String::new(), 0, false, false, 0, false, None)
    }

    pub fn is_empty_slot(&self) -> bool {
        self.name.is_empty()
    }

    /// The row the card is played as in a form: the first row of its list in that form, else the
    /// card itself, which it is for the basic form too.
    pub fn form_row(&self, kind: i32) -> &MatchCard {
        if kind == Self::BASIC_FORM {
            return self;
        }
        self.evolved_spells
            .iter()
            .find(|row| row.form == kind)
            .unwrap_or(self)
    }
}

impl Card for MatchCard {
    fn force_to_starting_hand(&self) -> bool {
        self.force_to_starting_hand
    }

    fn omit_from_starting_hand(&self) -> bool {
        self.omit_from_starting_hand
    }

    fn absent(&self) -> bool {
        self.is_empty_slot()
    }
}
