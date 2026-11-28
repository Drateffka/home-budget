# ADR-0017: App name and logo

- **Date:** 2026-11-27
- **Status:** Accepted

## Context

The working title was "Home Budget". The owner rejected the first name candidates and asked for something based on her Jack Russell terrier Odi (Odyseusz). From the second list ("Good Boy Budget" among others) she proposed her own variant.

## Decision

- **Product name: "Bad Boy Budget"**, written without an apostrophe. "Bad Boy" is a compound noun used as a modifier, as in "Good Boy Budget", and the name keeps the B-B-B alliteration.
- The possessive "Bad Boy's Budget" (Odi's budget) is grammatically valid but was rejected as clunkier.
- **Logo:** Odi's head in profile, wearing black sunglasses, as a flat vector inside a sage circle:
  - colours: accent `#2F6B4F`, tan `#C8874A` and `#9A5F2E`, white, ink `#1F2420`;
  - files: `assets/logo/odi-mark.svg` (source) and `assets/logo/odi-mark-1024.png` (input for `tauri icon`, which generates all app icons in `src-tauri/icons/`).
- The repository and folder name stay `home-budget`. The product name is used in `tauri.conf.json` (`productName`, window title), the UI and the installers.

## Consequences

- The name is the same in Polish and English; only the tagline is translated ("Odi pilnuje Twoich pieniędzy" / "Odi keeps an eye on your money").
- The logo must stay readable at 32 px, so it is built from simple shapes.
- "Bad Boy" is a common phrase used by other brands. That is acceptable for a private family app that is not distributed publicly.

## Alternatives considered

- Odi, Aport, Odyseja, Odi's Den, Good Boy Budget, Fetch (see [log](../log.md)).
