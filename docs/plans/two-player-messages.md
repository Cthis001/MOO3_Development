# Plan: messages between two players (row 8.4)

Source: QA copy B, two players, build 639a41e6 (2026-12-30 UTC). Three texts to check against the original:

1. A technology gift arrives with "exchange items with us", though the files hold "a gift of ..." lines.
2. A Peace Accord ends "on these terms: ." with nothing after the colon; the string ends in `%value%`.
3. A spy is reported captured (`SPY26`) and slain (`SPY19`) in one turn.

Steps: read each in the original's program, compare with the port, correct what differs with a test, note the rest.

## Outcome (2026-12-29)

**No difference, so nothing in the game changed.** Read in the program, not seen on the original's screen.

1. **Gift.** `0x5cbcb0` calls kinds 31 to 33 `Exchange`, whose words are "exchange items with us". The class with the gift
   lines, `Offer`, is set for no message (bug 177, [traced before](gift-message.md)).
2. **Peace Accord.** `%value%` is read from a field of the message record (`0x5cd230`, `0x957f84` + `0x118`). It starts
   empty, and nothing in the program writes it, so nothing follows the colon (bug 117, wording corrected).
3. **Spy.** The turn step runs the secret police (phase 3) before the spies act (phase 5). A spy jailed in phase 3 is already
   in prison in phase 5, can be questioned again and killed. Each step posts its own line, and none is taken back.

Details: [diplomacy.md](../reverse-engineering/diplomacy.md), "The ambassador's words";
[spies.md](../reverse-engineering/spies.md), "The five spy phases". Two tests hold 2 and 3.
