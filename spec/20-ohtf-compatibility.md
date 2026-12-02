# 20. OHTF compatibility API

Callers opt in by using `nhs_number::ohtf`. This module follows the [OHTF shared conformance fixture](https://github.com/ohtf/nhs-number-py/blob/36e6a40e4b4359454f67b7df0ad16594e6fbf41e/tests/vectors/nhs_number_cases.json). It does not change the strict parser, serialisation, Modulus 11 functions, issuable-range predicate, testable bounds or sampler.

### 20.1 Normalisation [R24]

Trim surrounding whitespace. Accept ten ASCII digits, or `3-3-4` digit groups separated consistently by one ASCII space or one ASCII hyphen. Reject mixed separators and non-ASCII digits. Normalisation returns `None` for unparseable input and does not check the check digit. Left-pad non-negative integers to ten digits. Reject negative integers and integers with more than ten digits.

These are library compatibility rules, not UI instructions. See [§18.6](18-open-questions-and-divergences.md#186-ohtf-compatibility-and-existing-behaviour) for the outstanding input-policy questions.

### 20.2 Region and range classification [R25]

Use inclusive ten-digit numeric bounds. The first supported value is `10`; smaller values have no region. `region_of` checks shape and range, independent of the check digit or CHI date. The three unallocated bands share one region; the two England/Wales/Isle of Man bands share another. The `Eire` range represents the ten-digit segment used within the Irish IHI, not the full IHI. See the [Python discussion of the CHI boundary](https://github.com/ohtf/nhs-number-py/issues/59).

OHTF's synthetic designation does not replace the crate's narrower testable range (§7) or imply that a number has or has not been issued.

### 20.3 Validation [R26]

Normalise first. If the caller specifies a region, reject numbers outside it. Without a region constraint, a number outside named ranges may still pass the checksum ([Python issue 44](https://github.com/ohtf/nhs-number-py/issues/44)). Use the existing Modulus 11 calculation. A result of `10` cannot match any stored decimal digit.

For numbers in the Scottish range, first require a real calendar date in `DDMMYY` order. Map `00`–`68` to 2000–2068 and `69`–`99` to 1969–1999 to match the reference library. Accept either Modulus 11 or the alternate Modulus 10 check digit, unless `check_mod10` is false. The Modulus 10 calculation doubles alternate digits starting with the first of the nine, subtracts nine from products above nine, and uses the tens complement of the sum modulo ten (zero for a multiple of ten). See [Public Health Scotland's CHI guidance](https://code.publichealthscotland.scot/phsmethods/articles/chi-operations.html#changes-to-chi-numbers-august-2026-inclusion-of-modulus-10-check) and [Python issue 107](https://github.com/ohtf/nhs-number-py/issues/107).

A pass is a structural check. It neither establishes allocation nor verifies identity or the patient's date of birth.
