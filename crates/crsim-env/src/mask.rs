//! The legality mask: what the player's screen offers.

use std::sync::{Arc, OnceLock};

use crsim_core::battle::deploy::deploy_card::DeployCard;
use crsim_core::battle::deploy::{deploy_mask, placement_search};
use crsim_core::battle::r#match::hand::Hand;

use crate::fault::{core, core_or_unsupported};
use crate::ladder::LadderEnv;
use crate::schema::*;
use crate::seat_view;

/// Per seat, the game grid's tile of each tile of the seat's frame.
fn game_tiles() -> &'static [[usize; len::TILES]; 2] {
    static TILES_OF: OnceLock<Box<[[usize; len::TILES]; 2]>> = OnceLock::new();
    TILES_OF.get_or_init(|| {
        let mut tiles = Box::new([[0; len::TILES]; 2]);
        for seat in 0..2 {
            for row in 0..len::ROWS {
                for col in 0..len::COLS {
                    let game_col = game_x(seat as i32, col as i32) / TILE_UNITS;
                    let game_row = game_y(seat as i32, row as i32) / TILE_UNITS;
                    tiles[seat][row * len::COLS + col] = (game_row * COLS + game_col) as usize;
                }
            }
        }
        tiles
    })
}

impl LadderEnv {
    fn slot_level(&self, seat: i32, slot: usize) -> i32 {
        let deck_index = self.ladder().side(seat).hand.slots()[slot];
        if deck_index == Hand::EMPTY { self.shared.config.level } else { self.level(seat, deck_index) }
    }

    pub(crate) fn mask(&mut self, m: &mut [u8], seat: i32) {
        m.fill(0);
        m[WAIT as usize] = 1;
        let landing = self.shared.config.mask_version == MASK_LANDING_TILES;
        let open = !self.done && self.tick() >= self.ladder().start_cooldown_ticks;
        if open && !landing {
            for k in 0..len::HAND_SLOTS {
                let level = self.slot_level(seat, k);
                let standard = self.standard.as_mut().expect("a battle");
                let commands = &mut self.commands;
                let Ok(tried) = core_or_unsupported(|| commands.try_card(standard, seat, k as i32, level)) else {
                    continue;
                };
                if tried.given() {
                    let from = 1 + k * len::TILES;
                    m[from..from + len::TILES].fill(1);
                }
            }
        }
        if open && landing {
            self.see_field(seat);
            for k in 0..len::HAND_SLOTS {
                let level = self.slot_level(seat, k);
                let Ok(Some(lands)) = core_or_unsupported(|| {
                    let standard = self.standard.as_mut().expect("a battle");
                    let cards = self.commands.search_cards(standard, seat, k as i32, level);
                    self.landing_tiles(seat, &cards)
                }) else {
                    continue;
                };
                let from = 1 + k * len::TILES;
                for (t, &tile) in game_tiles()[seat as usize].iter().enumerate() {
                    m[from + t] = u8::from(lands[tile]);
                }
            }
        }
        // The match does not gate an ability command on its start cooldown: no champion stands before.
        for k in 0..len::ABILITY_SLOTS {
            if self.done {
                break;
            }
            let Some(unit) = self.find_ability_unit(seat, k as i32) else { continue };
            let standard = self.standard.as_mut().expect("a battle");
            let id = standard.world.base_id(unit);
            let commands = &mut self.commands;
            let Ok(tried) = core_or_unsupported(|| commands.try_ability_by_id(standard, seat, id)) else {
                continue;
            };
            if tried.given() {
                m[ability(k as i32) as usize] = 1;
            }
        }
    }

    fn see_field(&mut self, seat: i32) {
        let standard = self.standard.as_ref().expect("a battle");
        let now: Vec<_> = core(|| {
            let mut now = standard.placement_entities(|w, e| seat_view::sees(w, seat, e));
            now.retain(deploy_mask::reads);
            now
        });
        let s = seat as usize;
        if now != self.field_seen[s] {
            self.field_seen[s] = now;
            self.landing_seen[s].clear();
        }
    }

    fn landing_tiles(&mut self, seat: i32, cards: &[Arc<DeployCard>]) -> Option<Arc<Vec<bool>>> {
        let standard = self.standard.as_ref().expect("a battle");
        let map = standard.world.tile_map;
        let s = seat as usize;
        let mut lands: Option<Arc<Vec<bool>>> = None;
        for card in cards {
            let own = match self.landing_seen[s].get(&card.name) {
                Some(own) => own.clone(),
                None => {
                    let field = &self.field_seen[s];
                    let own = Arc::new(core(|| {
                        placement_search::landing_tiles(map, card, &placement_search::mask(map, card, seat, field))
                    }));
                    self.landing_seen[s].insert(card.name.clone(), own.clone());
                    own
                }
            };
            lands = Some(match lands {
                None => own,
                // A Mirror whose item repeats a listed play: the giving searches both cards.
                Some(both) => Arc::new(both.iter().zip(own.iter()).map(|(a, b)| *a && *b).collect()),
            });
        }
        lands
    }
}
