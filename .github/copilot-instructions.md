# Copilot instructions

## Project

This is a Rust 2021 library that parses already-rendered HTML from Paraná's
NFC-e consultation page into typed receipt data. The library does not fetch
pages or make network requests; `examples/fetch_nfce.rs` is a small optional
HTTP example.

## Code map

- `src/lib.rs` contains the public data types, HTML parsing implementation,
  and unit tests.
- `examples/fetch_nfce.rs` demonstrates fetching a page and calling
  `parse_nfce_html`.
- `.github/workflows/ci.yml` defines the CI checks.

## Implementation guidance

- Keep page fetching separate from parsing. Core parser changes should work
  from an `&str` of HTML and must not add network behavior to the library.
- Follow the existing public data model and use `Option` for fields that may
  be absent from a receipt. Return `ParseError::NotNfcePage` when the input
  does not contain the expected receipt container.
- Parse monetary and quantity values with `rust_decimal::Decimal`, not
  floating-point types. Preserve support for Brazilian-formatted numbers
  such as `1.234,56`.
- Use the existing `scraper`-based selector and text helpers where practical.
  Keep selectors aligned with the Paraná NFC-e page structure.
- Add or update focused unit tests in `src/lib.rs` when changing parsing
  behavior. Prefer representative inline HTML fixtures; tests should not
  require live network access.
- Keep dependencies minimal and consistent with `Cargo.toml`; HTTP access
  belongs only in the example.

## Validation

Run the CI checks after Rust code changes:

```sh
cargo test --locked --all-targets
cargo test --locked --doc
```
