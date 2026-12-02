---
name: test-plan
description: Step-by-step procedure for a QA task, including how to combine several branches and record evidence
---

# QA procedure

1. `expand` every upstream task to read their SUMMARY.md. Note the branches and claimed verification.
2. Prepare a scratch checkout:
   ```sh
   cd /workspace/<project> && git fetch origin && git switch --detach origin/main
   git merge --no-edit origin/backend/<slug> origin/frontend/<slug>   # only the branches that exist
   ```
   A merge conflict is itself a `CHANGES` verdict; report the files.
3. Build and run the full test suite. Save output: `<cmd> 2>&1 | tee -a /artifacts/<task_id>/qa.log`.
4. Turn every acceptance criterion into a concrete check and run it. Record each as `PASS` / `FAIL` with the command.
5. Try at least three edge cases.
6. Write VERDICT:
   ```
   APPROVE            (or CHANGES)
   ## Checks
   - [PASS] <criterion>: <command>
   - [FAIL] <criterion>: <command>
     expected: ...
     actual: ...
   ```
7. Write SUMMARY.md with the counts and the verdict, then finish.
