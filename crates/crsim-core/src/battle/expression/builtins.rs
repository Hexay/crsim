//! The functions every expression may call: min, max, abs, clamp, select and the two logarithms
//! times 10000, each of fixed arity, names matched without regard to case.

use crsim_tables::num_parse;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Builtin {
    pub id: i32,
    pub arguments: i32,
}

const BY_NAME: [(&str, Builtin); 7] = [
    (
        "min",
        Builtin {
            id: 1,
            arguments: 2,
        },
    ),
    (
        "max",
        Builtin {
            id: 2,
            arguments: 2,
        },
    ),
    (
        "abs",
        Builtin {
            id: 3,
            arguments: 1,
        },
    ),
    (
        "clamp",
        Builtin {
            id: 4,
            arguments: 3,
        },
    ),
    (
        "select",
        Builtin {
            id: 5,
            arguments: 3,
        },
    ),
    (
        "logx10000",
        Builtin {
            id: 6,
            arguments: 1,
        },
    ),
    (
        "log10x10000",
        Builtin {
            id: 7,
            arguments: 1,
        },
    ),
];

pub fn resolve(name: &str) -> Option<Builtin> {
    let lower = name.to_lowercase();
    BY_NAME.iter().find(|(n, _)| *n == lower).map(|(_, b)| *b)
}

/// Panics on an unknown id.
pub fn call(id: i32, a: &[i32]) -> i32 {
    match id {
        1 => a[0].min(a[1]),
        2 => a[0].max(a[1]),
        // The magnitude of the lowest integer is itself, as a 32-bit negate leaves it.
        3 => a[0].wrapping_abs(),
        4 => a[0].max(a[1]).min(a[2]),
        5 => {
            if a[0] != 0 {
                a[1]
            } else {
                a[2]
            }
        }
        // Gotcha: ln/log10 may differ from other libms by an ulp; unused by 16.635.8.
        6 => num_parse::round(f64::from(a[0]).ln() * 10000.0) as i32,
        7 => num_parse::round(f64::from(a[0]).log10() * 10000.0) as i32,
        _ => panic!("no builtin {id}"),
    }
}
