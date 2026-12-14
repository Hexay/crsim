//! The plays placed, as the other side's screen shows them: the card, the point and the
//! evolution cycle diamond each show on their own tick.

use crsim_core::battle::battle::STEP_MS;
use crsim_core::battle::deploy::deploy_card::DeployCard;
use crsim_core::battle::r#match::match_card::MatchCard;
use crsim_core::battle::r#match::match_side::MatchSide;
use crsim_core::battle::unit::standard1v1_battle::Play;
use crsim_core::pathfinding::grid_entity_state;
use crsim_core::pathfinding::math::fixed_math;

use super::LadderEnv;
use super::records::SeenPlay;
use crate::fault::{built, core};
use crate::schema::len::ENEMY_PLAY_ROWS;
use crate::schema::{self, DECK_SIZE};
use crate::seat_view::TRAIL_NAMES_CARD;
use crate::vocab::DECK_TABLES;

impl LadderEnv {
    pub(crate) fn track_plays(&mut self) {
        let step = self.tick() - 1;
        let count = self.battle().book.plays.len();
        while self.plays_tracked < count {
            let play = &self.battle().book.plays[self.plays_tracked];
            if play.result.as_ref().is_some_and(|r| r.placed()) {
                let play = play.clone();
                self.place(&play);
            }
            self.plays_tracked += 1;
        }
        for side in 0..2 {
            let mut i = 0;
            while i < self.plays_open[side].len() {
                let p = self.plays_open[side][i];
                self.follow(p, step);
                if self.seen[p].settled() {
                    self.plays_open[side].remove(i);
                } else {
                    i += 1;
                }
            }
        }
    }

    fn place(&mut self, play: &Play) {
        let side = play.side & 1;
        let own = self.ladder().side(side);
        let (index, cast, form, cost, stop_ms) = if let Some(mirror) = &play.mirror {
            let cast = mirror.repeats.as_ref().map(|r| r.name.clone());
            let stop = mirror.repeats.as_ref().map_or(0, |r| r.elixir_production_stop_time_ms);
            (mirror.index, cast, 0, mirror.cost, stop)
        } else if let Some(variant) = &play.variant {
            (variant.index, Some(variant.spell.clone()), 0, variant.cost, variant.elixir_production_stop_time_ms)
        } else if let Some(item) = &play.evolution {
            let stop = item.spell.elixir_production_stop_time_ms;
            (item.index, Some(item.spell.name.clone()), item.field, item.cost, stop)
        } else {
            return;
        };
        let card_name = own.deck()[index as usize].name.clone();
        let cast_name = cast.clone().unwrap_or_else(|| card_name.clone());
        let records = self.battle().world.records();
        let kind = kind(&core(|| built(records.card(&cast_name))));
        let mut need = 0;
        let mut diamond_tick = -1;
        if play.evolution.is_some() && form == 0 && own.slot_flags(index) & MatchSide::EVOLUTION_SLOT != 0 {
            need = own.deck()[index as usize].form_row(MatchCard::EVO_FORM).dark_elixir_cost;
            diamond_tick = self.diamond_tick(side, &card_name, play);
        }
        // The play's count among the side's placed plays is the deploy count its cast carries.
        let deploy_index = self.placed_count[side as usize];
        self.placed_count[side as usize] += 1;
        let result = play.result.as_ref().expect("a placed play");
        let vocabulary = &self.shared.vocabulary;
        let mut seen = SeenPlay {
            side,
            card: vocabulary.id(&card_name),
            cast: vocabulary.id(&cast_name),
            card_name,
            index,
            cast_name: cast,
            form,
            tick: play.tick,
            placed_x: result.x,
            placed_y: result.y,
            kind,
            mirror: play.mirror.is_some(),
            cost,
            production_stop_ms: stop_ms,
            evolution_need: need,
            diamond_tick,
            tunnellers: if kind == schema::PLAY_TUNNEL { play.units.clone() } else { Vec::new() },
            projectiles: Vec::new(),
            card_shown: false,
            point_shown: false,
            x: 0,
            y: 0,
            point_tick: -1,
            diamond_shown: false,
        };
        if kind == schema::PLAY_LAUNCHED {
            let w = &self.standard.as_ref().expect("a battle").world;
            for &e in w.holder.entities() {
                if let Some(projectile) = w.as_proj(e)
                    && projectile.side == side
                    && projectile.deploy_index == deploy_index
                    && !self.aim_hidden.contains(&e)
                {
                    seen.projectiles.push(e);
                    self.aim_hidden.insert(e);
                }
            }
        }
        let p = self.seen.len();
        self.seen.push(seen);
        let s = side as usize;
        if self.plays_placed[s].len() == ENEMY_PLAY_ROWS {
            self.plays_placed[s].remove(0);
        }
        self.plays_placed[s].push(p);
        self.plays_open[s].push(p);
        self.plays_now[s].push(p);
        self.follow(p, play.tick);
        if self.seen[p].settled() {
            self.plays_open[s].retain(|&o| o != p);
        }
    }

    fn diamond_tick(&mut self, side: i32, card_name: &str, play: &Play) -> i32 {
        let info = match self.evolution_info.get(card_name) {
            Some(&info) => info,
            None => {
                let info = self.read_evolution_info(card_name);
                self.evolution_info.insert(card_name.to_owned(), info);
                info
            }
        };
        let mut ticks = info[0] / STEP_MS;
        if info[1] >= 1 {
            let standard = self.battle_mut();
            let king = standard.world.king_tower(side).expect("a king tower");
            let view = &standard.world.we(king).view;
            let result = play.result.as_ref().expect("a placed play");
            ticks += fixed_math::guarded_distance(result.x - view.x, result.y - view.y) / info[1];
        }
        play.tick + ticks
    }

    fn read_evolution_info(&self, card_name: &str) -> [i32; 2] {
        let tables = &self.shared.tables;
        let names = tables.table_names();
        for table in DECK_TABLES {
            if !names.iter().any(|n| n == table) {
                continue;
            }
            let table = tables.table(table).expect("a listed table");
            if table.has(card_name) {
                let row = table.row(card_name).expect("a row it has");
                let int = |c| row.int_value(c).unwrap_or_else(|r| panic!("{r}"));
                return [int("EvoInfoDelay"), int("EvoInfoSpeed")];
            }
        }
        [0, 0]
    }

    fn follow(&mut self, p: usize, step: i32) {
        if !self.seen[p].point_shown {
            let play = &self.seen[p];
            match play.kind {
                schema::PLAY_TUNNEL => {
                    let w = &self.battle().world;
                    let up = play.tunnellers.iter().find(|&&u| w.we(u).view.state != grid_entity_state::SPAWN_PATHFIND);
                    if let Some(&unit) = up {
                        // It came up: its card, and where it came up.
                        let view = &w.we(unit).view;
                        let (x, y) = (view.x, view.y);
                        self.show_point(p, x, y, step);
                    }
                }
                schema::PLAY_LAUNCHED => {
                    // Shown where it lands; a cast whose projectile was not found shows the point at once.
                    let w = &self.battle().world;
                    let landed = play.projectiles.is_empty() || play.projectiles.iter().any(|&e| w.proj(e).released);
                    if landed {
                        let (x, y) = (play.placed_x, play.placed_y);
                        self.show_point(p, x, y, step);
                    }
                }
                _ => {
                    let (x, y) = (play.placed_x, play.placed_y);
                    self.show_point(p, x, y, step);
                }
            }
        }
        let play = &self.seen[p];
        if !play.card_shown && (play.kind != schema::PLAY_TUNNEL || TRAIL_NAMES_CARD) {
            self.show_card(p);
        }
        let play = &self.seen[p];
        if play.point_shown && !play.card_shown {
            self.show_card(p);
        }
        let play = &self.seen[p];
        if play.diamond_tick >= 0 && !play.diamond_shown && play.card_shown && play.point_shown && step >= play.diamond_tick {
            let (side, need) = (play.side as usize, play.evolution_need);
            self.seen[p].diamond_shown = true;
            let name = self.seen[p].card_name.clone();
            let progress = self.evolution_seen[side].entry(name).or_insert([0, need]);
            progress[0] = (progress[0] + 1).min(progress[1]);
        }
    }

    fn show_point(&mut self, p: usize, x: i32, y: i32, step: i32) {
        for e in &self.seen[p].projectiles {
            self.aim_hidden.remove(e);
        }
        let play = &mut self.seen[p];
        play.point_shown = true;
        play.x = x;
        play.y = y;
        play.point_tick = step;
    }

    fn show_card(&mut self, p: usize) {
        self.seen[p].card_shown = true;
        let play = &self.seen[p];
        let seen = &mut self.enemy_seen[(1 - play.side) as usize];
        see(seen, &play.card_name);
        // A Mirror's play shows the card it repeated too.
        if play.mirror
            && let Some(cast) = &play.cast_name
        {
            see(seen, cast);
        }
        let progress = &mut self.evolution_seen[play.side as usize];
        if play.form == schema::FORM_EVOLVED && !play.mirror {
            let deck = self.standard.as_ref().expect("a battle").ladder().expect("a match").side(play.side).deck();
            let need = deck[play.index as usize].form_row(MatchCard::EVO_FORM).dark_elixir_cost;
            progress.insert(play.card_name.clone(), [0, need]);
        } else if play.form == schema::FORM_HERO
            && let Some(marked) = progress.get_mut(&play.card_name)
        {
            marked[0] = 0;
        }
    }
}

fn kind(card: &DeployCard) -> i32 {
    if !card.spell() {
        let tunnels = card.unit_at(0).expect("a troop card's unit").spawn_pathfind_speed != 0;
        return if tunnels { schema::PLAY_TUNNEL } else { schema::PLAY_TROOP };
    }
    if card.spell_as_deploy {
        return schema::PLAY_THROWN;
    }
    if card.projectile.is_some() { schema::PLAY_LAUNCHED } else { schema::PLAY_AREA }
}

fn see(seen: &mut Vec<String>, card: &str) {
    if !seen.iter().any(|s| s == card) && seen.len() < DECK_SIZE as usize {
        seen.push(card.to_owned());
    }
}
