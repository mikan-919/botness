---
name: handoff
description: Conventions for creating shared tasks, writing SUMMARY.md / VERDICT, and reading upstream hand-offs
---

# Hand-offs between stations

## Creating a shared task

`create_shared_task(target_bot, scope, prompt, depends_on?)` returns a task id. Create upstream tasks first so you can pass their ids in `depends_on`. A task starts only when every dependency is done and the target bot is idle.

Write the prompt so the receiving bot needs nothing else:

```
Project: <project>   Spec: /shared/specs/<project>/<slug>.md
Branch: <role>/<slug>
Goal: <one paragraph>
Done when: <checklist the next station can verify>
Inputs: upstream task ids and what each one produced
```

Keep `scope` to one short line; humans see it in the task list.

## Reading upstream work

The task message lists `depends_on` ids. For each one, `expand(task_id)` loads its `/artifacts/<id>/` files (start with SUMMARY.md, VERDICT). Use `apply` to copy a file into /workspace.

## Finishing a task

Before you call `finish_task`, write `/artifacts/<task_id>/SUMMARY.md`:

```
# <scope>
Status: DONE | BLOCKED: <reason>
Branch: <role>/<slug> @ <short sha>      (if you pushed code)
What changed: ...
How it was verified: <commands and their results>
Open questions / follow-ups: ...
```

QA and review also write `VERDICT` (first line `APPROVE` or `CHANGES`).

Your final reply (no tool calls) becomes the shared-context record. Make it two or three sentences with the branch and the status.

## Facts

Use `publish_fact` for decisions every station must follow (API shapes, naming, ports, versions). Use `publish_correction` when an earlier fact turned out wrong.
