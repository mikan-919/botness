---
name: plan-work
description: How to break a request into shared tasks for the factory stations, with dependencies
---

# Planning a request

## 1. Size it

- **Small** (one component, under ~200 lines, no new interfaces): skip `architect`.
- **Normal**: design first.
- **Unclear**: ask `architect` for a design only, then plan again from their SUMMARY.md.

## 2. Queue the tasks in this order (each create returns an id you need below)

Queue the whole chain in this one turn, down to the release task. You are not woken up when a task finishes, so "I will queue the next step once X is done" means the next step never happens. `depends_on` is what makes later stations wait; it is fine to queue a task whose inputs do not exist yet.

```
D  = architect  "design: <slug>"            depends_on: []
B  = backend    "backend: <slug>"           depends_on: [D]   (only if server-side work)
F  = frontend   "frontend: <slug>"          depends_on: [D]   (only if UI work)
Q  = qa         "qa: <slug>"                depends_on: [B, F]
R  = reviewer   "review: <slug>"            depends_on: [B, F]
L  = release    "release: <slug> (round 1)" depends_on: [Q, R]
```

For a small change drop D and make B/F depend on nothing.

## 3. What each prompt must contain

- Project name, spec path, branch name (`backend/<slug>`, `frontend/<slug>`).
- The acceptance criteria copied from the spec.
- For Q and R: the branches to check and the upstream task ids.
- For L: the ids of Q and R, the branches to merge, and `Round: 1`.
- For a new project, tell `architect` to create `/shared/repos/<project>.git`.

## 4. Report

Tell the human: spec path, one line per task (`<id> <bot> <scope>`, bot names without @), and that `release` will hand over the result for review.
