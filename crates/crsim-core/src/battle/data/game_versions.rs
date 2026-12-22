//! The game data versions and clients the simulator knows by name.

pub const DATA_16_635_3: &str = "16.635.3";

pub const DATA_16_635_8: &str = "16.635.8";

pub const CLIENT_16_635_1: &str = "16.635.1";

/// Only looked up, never iterated in an order that matters.
pub const CLIENT_16_635_1_DATA: [&str; 2] = [DATA_16_635_3, DATA_16_635_8];

/// The 17.456 APK baseline set (content sha ab747973…); see `client_17_456`.
pub const DATA_17_456_261204: &str = "17.456.261204";

/// A device set (content sha dacb419a…), a logic alias of 17.456.261204 whose
/// tables are built only when every file the export reads is the same in both sets.
pub const DATA_17_456_261206: &str = "17.456.261206";

/// The update served from 2026-12-03 (content sha 4637f685…).
pub const DATA_17_456_261209: &str = "17.456.261209";

/// The update served from 2026-12-07 09:00 UTC (content sha 68fd183c…).
pub const DATA_17_456_261210: &str = "17.456.261210";

/// The update served by 2026-12-22 (content sha 666a01ab…): Barbarian King and Archer Queen evo rebalance.
pub const DATA_17_456_261213: &str = "17.456.261213";

pub const CLIENT_17_456_261206: &str = "17.456.261206";

/// Played with the 17.456 changes refused (`client_17_456`).
pub const CLIENT_17_456_261206_DATA: [&str; 5] = [
    DATA_17_456_261204,
    DATA_17_456_261206,
    DATA_17_456_261209,
    DATA_17_456_261210,
    DATA_17_456_261213,
];
