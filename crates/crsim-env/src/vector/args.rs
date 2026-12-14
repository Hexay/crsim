use super::VecEnv;
use crate::config::SideSetup;
use crate::ladder::ResetArgs;
use crate::schema::DECK_SIZE;

impl VecEnv {
    /// Flat card names and slot flags, `count * 8` a side.
    pub fn args_of(
        count: usize,
        deck0: &[String],
        deck1: &[String],
        slots0: Option<&[i32]>,
        slots1: Option<&[i32]>,
        setups: [Option<&[Option<SideSetup>]>; 2],
    ) -> Result<Vec<ResetArgs>, String> {
        let n = DECK_SIZE as usize;
        if deck0.len() != count * n || deck1.len() != count * n {
            return Err(format!("each side needs {} card names, one deck per environment", count * n));
        }
        for slots in [slots0, slots1].into_iter().flatten() {
            if slots.len() != count * n {
                return Err(format!(
                    "each side's slot flags are {} values, one per card of each deck, got {}",
                    count * n,
                    slots.len()
                ));
            }
        }
        for setups in setups.into_iter().flatten() {
            if setups.len() != count {
                return Err(format!("each side's setups are {count}, one per environment, got {}", setups.len()));
            }
        }
        let flags = |s: Option<&[i32]>, i: usize| s.map_or(vec![0; n], |s| s[i * n..(i + 1) * n].to_vec());
        Ok((0..count)
            .map(|i| ResetArgs {
                seed: 0,
                decks: [deck0[i * n..(i + 1) * n].to_vec(), deck1[i * n..(i + 1) * n].to_vec()],
                slots: [flags(slots0, i), flags(slots1, i)],
                setups: [0, 1].map(|s| setups[s].and_then(|x| x[i].clone())),
            })
            .collect())
    }
}
