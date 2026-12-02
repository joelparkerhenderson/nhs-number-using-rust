// SPDX-License-Identifier: MIT OR Apache-2.0 OR GPL-2.0 OR GPL-3.0 OR BSD-3-Clause
//! Opt-in compatibility with the OHTF NHS Number libraries (spec §20).
//!
//! This module does not change the crate's parser, checksum or testable range.
//! Its checks cannot establish that an identifier was issued or belongs to a patient.

use crate::{NHSNumber, calculate_check_digit};

/// Classification under the OHTF range rules, independent of checksum validity.
///
/// ```
/// use nhs_number::ohtf::{Region, region_of};
/// assert_eq!(region_of("999 100 0003"), Some(Region::Synthetic));
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    /// One of the three unallocated bands.
    Unallocated,
    /// Scottish CHI.
    Scotland,
    /// Northern Ireland H&C numbers.
    NorthernIreland,
    /// The two bands for England, Wales and the Isle of Man.
    EnglandWalesIom,
    /// Reserved for testing and not to be issued.
    Reserved,
    /// The ten-digit segment used within the Irish IHI.
    Eire,
    /// The OHTF synthetic band; wider than this crate's testable range.
    Synthetic,
}

/// The inclusive numeric bands used by the OHTF compatibility API.
///
/// ```
/// use nhs_number::ohtf::NumberRange;
/// assert_eq!(NumberRange::Synthetic.bounds().1, 9_999_999_999);
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberRange {
    /// The unallocated band below Scotland.
    Unallocated1,
    /// The Scottish CHI band.
    Scotland,
    /// The unallocated band between Scotland and Northern Ireland.
    Unallocated2,
    /// The Northern Ireland band.
    NorthernIreland,
    /// The lower England, Wales and Isle of Man band.
    EnglandWalesIom1,
    /// The reserved band.
    Reserved,
    /// The upper England, Wales and Isle of Man band.
    EnglandWalesIom2,
    /// The band used within the Irish IHI.
    Eire,
    /// The unallocated band below the synthetic band.
    Unallocated3,
    /// The OHTF synthetic band, not the crate's testable range.
    Synthetic,
    /// The union of all the named regional bands.
    Full,
}

impl NumberRange {
    /// Return the inclusive lower and upper bounds of this band.
    ///
    /// ```
    /// use nhs_number::ohtf::NumberRange;
    /// assert_eq!(NumberRange::Full.bounds(), (10, 9_999_999_999));
    /// ```
    pub const fn bounds(self) -> (u64, u64) {
        match self {
            Self::Unallocated1 => (10, 99_999_999),
            Self::Scotland => (100_000_000, 3_112_999_999),
            Self::Unallocated2 => (3_113_000_000, 3_199_999_999),
            Self::NorthernIreland => (3_200_000_000, 3_999_999_999),
            Self::EnglandWalesIom1 => (4_000_000_000, 4_999_999_999),
            Self::Reserved => (5_000_000_000, 5_999_999_999),
            Self::EnglandWalesIom2 => (6_000_000_000, 7_999_999_999),
            Self::Eire => (8_000_000_000, 8_599_999_999),
            Self::Unallocated3 => (8_600_000_000, 8_999_999_999),
            Self::Synthetic => (9_000_000_000, 9_999_999_999),
            Self::Full => (Self::Unallocated1.bounds().0, Self::Synthetic.bounds().1),
        }
    }
}

const REGIONAL_RANGES: [(NumberRange, Region); 10] = [
    (NumberRange::Unallocated1, Region::Unallocated),
    (NumberRange::Scotland, Region::Scotland),
    (NumberRange::Unallocated2, Region::Unallocated),
    (NumberRange::NorthernIreland, Region::NorthernIreland),
    (NumberRange::EnglandWalesIom1, Region::EnglandWalesIom),
    (NumberRange::Reserved, Region::Reserved),
    (NumberRange::EnglandWalesIom2, Region::EnglandWalesIom),
    (NumberRange::Eire, Region::Eire),
    (NumberRange::Unallocated3, Region::Unallocated),
    (NumberRange::Synthetic, Region::Synthetic),
];

/// Options for the opt-in validator.
///
/// ```
/// use nhs_number::ohtf::ValidationOptions;
/// assert!(ValidationOptions::default().check_mod10);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationOptions {
    /// Require the number to fall in this region, if set.
    pub for_region: Option<Region>,
    /// Accept either checksum for CHI when true; otherwise require Modulus 11.
    pub check_mod10: bool,
}

impl Default for ValidationOptions {
    fn default() -> Self {
        Self {
            for_region: None,
            check_mod10: true,
        }
    }
}

fn parse(input: &str) -> Option<NHSNumber> {
    let input = input.trim();
    if let [_, _, _, b'-', _, _, _, b'-', _, _, _, _] = input.as_bytes() {
        return input.replace('-', " ").parse().ok();
    }
    input.parse().ok()
}

/// Return ten ASCII digits, or `None` for unparseable input (spec §20.1).
///
/// ```
/// use nhs_number::ohtf::normalize;
/// assert_eq!(normalize(" 999-100-0003 ").as_deref(), Some("9991000003"));
/// ```
pub fn normalize(input: &str) -> Option<String> {
    parse(input).map(|number| number.to_string().replace(' ', ""))
}

fn integer_digits(input: i64) -> Option<[i8; 10]> {
    if !(0..=NumberRange::Full.bounds().1 as i64).contains(&input) {
        return None;
    }
    let mut remaining = input;
    let mut digits = [0; 10];
    for digit in digits.iter_mut().rev() {
        *digit = (remaining % 10) as i8;
        remaining /= 10;
    }
    Some(digits)
}

/// Left-pad a non-negative integer to ten ASCII digits, or return `None`.
///
/// ```
/// use nhs_number::ohtf::normalize_integer;
/// assert_eq!(normalize_integer(9_991_000_003).as_deref(), Some("9991000003"));
/// assert_eq!(normalize_integer(-1), None);
/// ```
pub fn normalize_integer(input: i64) -> Option<String> {
    integer_digits(input).map(|digits| {
        digits
            .iter()
            .map(|&digit| char::from(b'0' + digit as u8))
            .collect()
    })
}

fn identifier_digits(identifier: &str) -> Option<[i8; 9]> {
    let bytes: &[u8; 9] = identifier.as_bytes().try_into().ok()?;
    if !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(bytes.map(|byte| (byte - b'0') as i8))
}

/// Calculate the Modulus 11 check digit for exactly nine ASCII digits.
///
/// `Some(10)` means no decimal digit fits. See [`crate::calculate_check_digit`].
///
/// ```
/// use nhs_number::ohtf::calculate_checksum;
/// assert_eq!(calculate_checksum("943476591"), Some(9));
/// ```
pub fn calculate_checksum(identifier: &str) -> Option<u8> {
    let mut digits = [0; 10];
    digits[..9].copy_from_slice(&identifier_digits(identifier)?);
    Some(calculate_check_digit(digits) as u8)
}

fn mod10(digits: &[i8; 9]) -> u8 {
    let sum: i16 = digits
        .iter()
        .enumerate()
        .map(|(index, &digit)| {
            let digit = i16::from(digit);
            if index % 2 == 0 {
                let doubled = digit * 2;
                if doubled > 9 { doubled - 9 } else { doubled }
            } else {
                digit
            }
        })
        .sum();
    ((10 - sum % 10) % 10) as u8
}

/// Calculate the CHI Modulus 10 check digit for exactly nine ASCII digits.
///
/// This arithmetic alone does not validate a CHI number; use [`is_valid`].
///
/// ```
/// use nhs_number::ohtf::calculate_checksum_mod10;
/// assert_eq!(calculate_checksum_mod10("999100000"), Some(2));
/// ```
pub fn calculate_checksum_mod10(identifier: &str) -> Option<u8> {
    Some(mod10(&identifier_digits(identifier)?))
}

fn classify(digits: [i8; 10]) -> Option<Region> {
    let value = digits
        .iter()
        .fold(0, |value, &digit| value * 10 + digit as u64);
    REGIONAL_RANGES.iter().find_map(|&(band, region)| {
        let (start, end) = band.bounds();
        (start..=end).contains(&value).then_some(region)
    })
}

/// Classify by numeric range without checking the checksum or CHI date.
///
/// ```
/// use nhs_number::ohtf::{Region, region_of};
/// assert_eq!(region_of("999 000 0000"), Some(Region::Synthetic));
/// ```
pub fn region_of(input: &str) -> Option<Region> {
    classify(parse(input)?.digits)
}

fn valid_chi_date(day: u8, month: u8, short_year: u8) -> bool {
    let year = u16::from(short_year) + if short_year <= 68 { 2000 } else { 1900 };
    let last_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => return false,
    };
    (1..=last_day).contains(&day)
}

fn validate(digits: [i8; 10], options: ValidationOptions) -> bool {
    let region = classify(digits);
    if options
        .for_region
        .is_some_and(|required| region != Some(required))
    {
        return false;
    }

    let is_chi = region == Some(Region::Scotland);
    if is_chi {
        let pair = |index: usize| (digits[index] * 10 + digits[index + 1]) as u8;
        if !valid_chi_date(pair(0), pair(2), pair(4)) {
            return false;
        }
    }
    let [identifier @ .., check_digit] = digits;
    check_digit == calculate_check_digit(digits)
        || (is_chi && options.check_mod10 && check_digit as u8 == mod10(&identifier))
}

/// Check a string using the OHTF rules, including CHI dates and optional region filtering.
///
/// ```
/// use nhs_number::ohtf::{Region, ValidationOptions, is_valid};
/// let options = ValidationOptions { for_region: Some(Region::Synthetic), ..Default::default() };
/// assert!(is_valid("999 100 0003", options));
/// ```
pub fn is_valid(input: &str, options: ValidationOptions) -> bool {
    parse(input).is_some_and(|number| validate(number.digits, options))
}

/// Check an integer after normalising it to ten digits. See [`is_valid`].
///
/// ```
/// use nhs_number::ohtf::{ValidationOptions, is_valid_integer};
/// assert!(is_valid_integer(9_991_000_003, ValidationOptions::default()));
/// ```
pub fn is_valid_integer(input: i64, options: ValidationOptions) -> bool {
    integer_digits(input).is_some_and(|digits| validate(digits, options))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_without_changing_the_strict_parser() {
        let actual = normalize("\t999-100-0003\n");
        let expect = Some("9991000003".into());
        assert_eq!(actual, expect);

        assert!("\t999-100-0003\n".parse::<NHSNumber>().is_err());
        for input in ["999 100-0003", "999-100-000\0", "999\u{a0}100\u{a0}0003"] {
            assert_eq!(normalize(input), None);
        }
    }

    #[test]
    fn normalizes_and_validates_integer_inputs() {
        let actual = normalize_integer(9_991_000_003);
        let expect = Some("9991000003".into());
        assert_eq!(actual, expect);

        for input in [-1, 10_000_000_000, i64::MAX] {
            assert_eq!(normalize_integer(input), None);
            assert!(!is_valid_integer(input, ValidationOptions::default()));
        }
    }

    #[test]
    fn exposes_both_calculations_without_changing_modulus_11() {
        let actual = (
            calculate_checksum("999100000"),
            calculate_checksum_mod10("999100000"),
        );
        let expect = (Some(3), Some(2));
        assert_eq!(actual, expect);

        for input in ["", "99910000", "9991000003", "99910000x"] {
            assert_eq!(calculate_checksum(input), None);
            assert_eq!(calculate_checksum_mod10(input), None);
        }
        // A matching Modulus 10 digit does not make a non-CHI value valid.
        assert!(!is_valid("9991000002", ValidationOptions::default()));
    }

    #[test]
    fn validates_only_when_the_requested_region_matches() {
        let options = ValidationOptions {
            for_region: Some(Region::Synthetic),
            check_mod10: false,
        };
        let actual = region_of("999 100 0003");
        let expect = Some(Region::Synthetic);
        assert_eq!(actual, expect);

        assert!(is_valid("999 100 0003", options));
        assert!(is_valid_integer(9_991_000_003, options));
        let options = ValidationOptions {
            for_region: Some(Region::Scotland),
            ..options
        };
        assert!(!is_valid("999 100 0003", options));
        assert!(!is_valid_integer(9_991_000_003, options));
        assert_eq!(region_of("999 100 0002"), Some(Region::Synthetic));
        assert!(!is_valid("not a number", ValidationOptions::default()));
    }

    #[test]
    fn regional_bands_tile_the_full_range() {
        let (start, end) = NumberRange::Full.bounds();
        let mut next = start;
        for (band, _) in REGIONAL_RANGES {
            let (actual, last) = band.bounds();
            let expect = next;
            assert_eq!(actual, expect);
            assert!(actual <= last);
            next = last + 1;
        }
        assert_eq!(next, end + 1);
        assert_ne!(NumberRange::Synthetic.bounds().0, 9_990_000_000);
        assert_eq!(crate::TESTABLE_MIN.to_string(), "999 000 0000");
    }

    #[test]
    fn checks_chi_calendar_dates_without_a_patient_identifier() {
        for (day, month, year, expect) in [
            (29, 2, 0, true),
            (29, 2, 68, true),
            (29, 2, 69, false),
            (29, 2, 96, true),
            (29, 2, 1, false),
            (31, 4, 20, false),
            (0, 1, 20, false),
            (1, 0, 20, false),
            (1, 13, 20, false),
        ] {
            let actual = valid_chi_date(day, month, year);
            assert_eq!(actual, expect);
        }
    }
}
