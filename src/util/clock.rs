//! Wall-clock stamps for the file header.

use jiff::{Timestamp, Zoned};

pub struct Stamps {
    /// `2026-11-04//20:02:11`
    pub utc: String,
    /// `2026-11-04//21:02:11 +01:00`
    pub local: String,
}

pub fn now() -> Stamps {
    let utc = Timestamp::now().strftime("%Y-%m-%d//%H:%M:%S").to_string();
    let local = Zoned::now().strftime("%Y-%m-%d//%H:%M:%S %:z").to_string();
    Stamps { utc, local }
}
