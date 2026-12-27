# A saved SitRep keeps its wordings

QA: the same original save shows another wording for a new spy in the port. Row 7.14.

1. Find when the original uses each line (`NEWSPY01` to `03`), and whether the save says which.
2. It does (last byte of a report, `0x588430`): use it in `sitrep::from_save`, with a test.
3. Check QA's save in the client, the notes, `handoff.md`, a pull request.
