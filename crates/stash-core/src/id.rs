//! [`ItemId`]: the content hash that identifies a library item.

use std::{fmt, str::FromStr};

use anyhow::Result;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::CoreError;

/// A 256-bit content hash of an item's original bytes.
///
/// Two files with the same bytes are the same item, which is how exact
/// duplicates are found. Serialized as 64 lowercase hex digits.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemId([u8; 32]);

impl ItemId {
    /// The id made of these hash bytes.
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The hash bytes.
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// The first 8 hex digits: short enough for file names and logs.
    pub fn short(&self) -> String {
        let mut text = String::with_capacity(8);
        for byte in &self.0[..4] {
            push_hex(&mut text, *byte);
        }
        text
    }
}

fn push_hex(text: &mut String, byte: u8) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    text.push(char::from(DIGITS[usize::from(byte >> 4)]));
    text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = String::with_capacity(64);
        for byte in self.0 {
            push_hex(&mut text, byte);
        }
        f.write_str(&text)
    }
}

impl fmt::Debug for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ItemId({})", self.short())
    }
}

impl FromStr for ItemId {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        let invalid = || CoreError::InvalidItemId(text.to_owned());
        if text.len() != 64 || !text.is_ascii() {
            return Err(invalid().into());
        }
        let mut bytes = [0_u8; 32];
        for (byte, pair) in bytes.iter_mut().zip(text.as_bytes().as_chunks::<2>().0) {
            let pair = std::str::from_utf8(pair).map_err(|_| invalid())?;
            *byte = u8::from_str_radix(pair, 16).map_err(|_| invalid())?;
        }
        Ok(Self(bytes))
    }
}

impl Serialize for ItemId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ItemId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn test_item_id_display_is_lowercase_hex_and_short_is_its_prefix() {
        let mut bytes = [0_u8; 32];
        bytes[0] = 0xAB;
        bytes[31] = 0x01;
        let id = ItemId::from_bytes(bytes);
        let text = id.to_string();
        assert_eq!(text.len(), 64);
        assert!(text.starts_with("ab000000"));
        assert!(text.ends_with("01"));
        assert_eq!(id.short(), "ab000000");
        assert_eq!(format!("{id:?}"), "ItemId(ab000000)");
        assert_eq!(id.as_bytes(), &bytes);
    }

    #[test]
    fn test_item_id_from_str_rejects_bad_text() {
        for text in ["", "ab", &"g".repeat(64), &"a".repeat(63), &"é".repeat(32)] {
            let error = text.parse::<ItemId>().err();
            assert!(
                matches!(
                    error.as_ref().and_then(|e| e.downcast_ref::<CoreError>()),
                    Some(CoreError::InvalidItemId(_))
                ),
                "{text}"
            );
        }
    }

    #[test]
    fn test_item_id_serde_uses_hex_text() -> Result<()> {
        let id = ItemId::from_bytes([7; 32]);
        let json = serde_json::to_string(&id).context("serialize")?;
        assert_eq!(json, format!("\"{}\"", "07".repeat(32)));
        let back: ItemId = serde_json::from_str(&json).context("deserialize")?;
        assert_eq!(back, id);
        assert!(serde_json::from_str::<ItemId>("\"xyz\"").is_err());
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_item_id_round_trips_through_text(bytes in any::<[u8; 32]>()) {
            let id = ItemId::from_bytes(bytes);
            let back: ItemId = id.to_string().parse()
                .map_err(|error: anyhow::Error| TestCaseError::fail(error.to_string()))?;
            prop_assert_eq!(back, id);
        }
    }
}
