---
name: integrate
description: Merge approved branches into main, or queue the next fix round when QA or review asked for changes
---

# Integrating a change

## 1. Read the verdicts

`expand` each QA / review task id from the prompt and read the first line of VERDICT.

## 2a. All APPROVE

```sh
cd /workspace/<project> && git fetch origin && git switch main && git pull --ff-only
git merge --no-ff -m "Merge <branch>: <scope>" origin/<branch>     # each branch
<full build and test>
git tag -a <slug>-$(date +%Y%m%d%H%M) -m "<scope>"
git push origin main --follow-tags
```

Add a `CHANGELOG.md` entry (newest first) in the same push. Then:

```
submit_deliverable(
  title = "<project>: <scope>",
  branch = "main",
  diff = <output of: git diff <main before merge>..main>,
  summary = <what changed, how it was verified, the tag, where the repo is: /shared/repos/<project>.git>
)
```

Finish the task with the tag name.

## 2b. Any CHANGES (round N < 3)

For each branch with problems, queue (keep the returned ids):

```
X = <owner bot> "fix: <slug> (round N+1)"   prompt: the VERDICT findings verbatim, branch, spec path
Q = qa          "qa: <slug> (round N+1)"     depends_on: [all X]
R = reviewer    "review: <slug> (round N+1)" depends_on: [all X]
L = release     "release: <slug> (round N+1)" depends_on: [Q, R]   prompt: Round: N+1, branches, ids of Q and R
```

Owner bot is the role prefix of the branch (`backend/…` → `backend`). Finish this task with `Round N: changes requested, queued round N+1` and the new ids.

## 2c. Round 3 still has CHANGES

Do not queue more. Call `ask_user` with the remaining findings and the options: accept as is, give guidance for one more round, or drop the change.
