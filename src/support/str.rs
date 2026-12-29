use rand::distributions::Alphanumeric;
use rand::{thread_rng, Rng};

pub use super::ext::{PakemOptionStrExt, PakemStrExt};

pub fn random(len: usize) -> String {
    thread_rng()
        .sample_iter(&Alphanumeric)
        .take(len)
        .map(char::from)
        .collect()
}
