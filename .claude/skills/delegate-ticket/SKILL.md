---
name: delegate-ticket
description: Delegate a GitHub ticket to a subagent, then review and close it. Use when asked to work through, build or implement one or more tickets in this repo.
---

You are the captain: subagents write the code, you check it.

Take tickets in dependency order, one at a time. They share one working tree, and each builds on the last.

1. **Pick** the lowest open ticket with no open blockers. The working tree must be clean.
2. **Spawn** one `general-purpose` subagent with the prompt below. Add only what the ticket and `BRIEF.md` don't say, such as a decision made in chat or a surprise from the last ticket.

   > Implement ticket #N in /Users/ehutchinson/CODES/translat-ed. First read `.claude/skills/delegate-ticket/BRIEF.md` and follow it. Then run `gh issue view N --comments`.
   > Extra context: …

3. **Check it works** when it reports back. Trust what you run, not the report:
   - Run the checks in `CLAUDE.md` yourself.
   - For UI work, open the PNGs and drive the real app.
   - Every "Done when" box needs evidence.
4. **Review the code**: run the `code-review` skill, with the commit before this ticket as the fixed point and the ticket as the spec. It checks standards and spec, so read the diff yourself for bugs: edge cases, data loss, error handling. For anything the user lives with over time, such as scheduling, ask the spec reviewer to simulate real use: a ticket's rules can be followed exactly and still play badly.
5. **Fix**: send the findings worth fixing to the same subagent in one message, so it keeps its context. Drop nitpicks. Then repeat step 3 and read the new changes. Rerun `code-review` only if the fix was a redesign.
6. **Close** the ticket: tick its boxes, comment with the commit and anything that differs from the ticket, then close it.
7. **Learn**: if the subagent lost time on something the next one will also hit, add it to `BRIEF.md`.

Ask the user only about product decisions that the ticket leaves open. Show them PNGs of new screens at the end, without stopping for approval.
