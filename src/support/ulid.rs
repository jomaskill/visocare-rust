use std::fmt;
use std::str::FromStr;

use laravel::prelude::*;
use laravel::str;
use serde::{Deserialize, Serialize};

/// A ULID in uppercase, as the PHP app's `(string) Str::ulid()` writes it.
///
/// `laravel::str::Ulid` binds in lowercase, and Postgres compares text by
/// case, so it would never match the rows the two apps share.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Newtype)]
pub struct Ulid(String);

impl Ulid {
    pub fn generate() -> Self {
        str::ulid().into()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<str::Ulid> for Ulid {
    fn from(ulid: str::Ulid) -> Self {
        Self(ulid.to_string().to_ascii_uppercase())
    }
}

impl FromStr for Ulid {
    type Err = <str::Ulid as FromStr>::Err;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.parse::<str::Ulid>().map(Self::from)
    }
}

impl fmt::Display for Ulid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ulids_are_uppercase_whatever_case_they_were_typed_in() {
        let generated = Ulid::generate().to_string();
        assert_eq!(generated, generated.to_ascii_uppercase());

        let typed: Ulid = "01jfz8q4v6s3m2n1p0r9t7w5xy".parse().expect("a valid ulid");
        assert_eq!(typed.as_str(), "01JFZ8Q4V6S3M2N1P0R9T7W5XY");

        assert!("not-a-ulid".parse::<Ulid>().is_err());
    }
}
