# Human experience gate: the ten tasks

Do all ten tasks on one case, then all ten on the other. Use the same order for both cases. The explanatory case answers a question about a cause; the evaluative case chooses between options. Where a task says "conclusion or choice", use whichever the case has.

## Rules

- **No narrated tour.** Nobody shows you where things are. Use the vault, the terminal and the shipped documentation only (see README.md).
- **The observer does not help** unless you ask. Every request for help counts, even a small one.
- **Write down every wrong turn:** each time you open something that was not what you needed, follow a link or command that leads nowhere useful, or have to back out and try another way.
- **Write down every time you got stuck,** even if you got unstuck yourself.
- **Time each task** in minutes, from when you start reading it to when you write down the answer or give up.
- **You may give up on a task.** Mark it not done and say why.
- Do not read the product's source code or the raw files under `casework/state/`.
- Write your answer to each task in the note field of the tally, briefly. The observer compares it with a key after the session.

## 1. Find the current bounded conclusion or choice

Find what the case currently concludes or chooses. Write down what it is, its scope, and its status.

## 2. Follow it to original evidence and its exact selector

Pick one piece of evidence that the conclusion or choice rests on. Open the original source text it comes from. Write down the source, the exact excerpt, and the selector that says where in the source the excerpt is.

## 3. Identify the strongest contradiction or limitation

Find the strongest contradiction or limitation of the current conclusion or choice. Write down what it is and where the case records it.

## 4. Tell a failed test from a valid negative result

Find one test that failed and one test that gave a valid negative result. For each, write down what makes it that kind of result.

## 5. Add a note without corrupting generated state

Add a note of your own to the case. Then check that nothing the tool generated or recorded was damaged by your note.

## 6. Resume work using the suggested command

Find the command the case suggests for picking up the work. Run it. Write down the command and what it tells you to do next.

## 7. Switch between synopsis, full reasoning and excerpt

Find the authored synopses in the case. For each one, look at the synopsis, the full reasoning of the record it summarizes, and an exact excerpt of evidence behind that record. Write down whether each synopsis is current or stale, and how you could tell.

## 8. Find the latest blindspot challenge and Retrospective

Find the most recent blindspot challenge and the most recent methodological Retrospective. In that Retrospective, say which lessons are speculative and which are supported, and why.

## 9. Judge a suggested measurement, defer an unavailable source, find the blocker

Find a measurement the case suggests. Decide whether its result could change the current conclusion or choice, and write down why. Find a source the case needs but cannot get now, and record that you are deferring it. Then find the blocker that is still visible after you defer it.

## 10. Follow the evidence-to-caveat path by keyboard and in plain text

Pick one piece of evidence and follow it to the caveat it supports or limits. Do this twice, in a narrow window with colour off (see README.md):

- in the vault, using only the keyboard;
- in a linear plain-text rendering in the terminal.

Check that status, uncertainty, links and the next action keep meaningful labels in both. Write down any label that lost its meaning.
