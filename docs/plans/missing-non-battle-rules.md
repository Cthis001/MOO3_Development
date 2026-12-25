# Plan: the rules outside battles the port lacked (rows 9.95 to 9.98)

Row 9.94 found nine gaps outside battles
([`unchecked-rule-functions.md`](../parity/unchecked-rule-functions.md)). This
plan ports gaps 1, 2, 3, 4, 7 and 9. Gaps 5 and 6 are #570's, gap 8 is left out on
purpose, and the battle gaps wait with row 8.1.

1. **Trace.** Read each function and its callers again in the program for what the
   findings leave open: which regions and reasons, the order of the steps, how a
   refund is rounded and where it goes, what a new roll draws and from which dice.
2. **Seats (9.95).** A region lost by the planet's owner loses the seats in its
   general areas (`0x6a2eb0`): a planet leaving its owner, and a region taken
   in a ground battle. Then a system's old main planet gives its seat and
   `System` buildings back for their cost (`0x6a53e0`).
3. **A dead empire's regions (9.97)** go back to the planet's owner (`0x6a56f0`).
4. **Small ones (9.98).** The new roll of a killed project (`0x55fe20`) and the
   spending split's second give-up test (`0x69f350`).
5. **Each** gets a failing test first, then the rule, kept off for turns of the
   build before by one new field of `PastRules`.
6. **Saves.** #569 and #570 each raise `PROTOCOL`; take the number after theirs and
   write the kept save last, after merging main.
7. **Check.** The whole test suite, and the tests on real saves on the PC.
8. **Queued areas past the fourth item (9.96, `0x6aea70`)** only once QA has seen it
   in the original. Its own pull request if the answer comes after this one.
9. Write-ups, plan rows, handoff, merge on green Windows and Linux.
