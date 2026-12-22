## What changes

## Proof: before and after

<!-- What a person sees or reads, before this change and after it: two screenshots (light and dark for a new screen), two command outputs, or two numbers. For a fix, the before is the bug happening. -->

| Before | After |
| --- | --- |
|  |  |

## How it was checked

- [ ] The test for this fails without the change (say which test, and that you saw it fail)
- [ ] Tried in the running app, not only in tests (say what you did)
- [ ] Journey added or changed for a user-visible change (`node apps/desktop/e2e/run.mjs <screen> --journey "<name>"`)
- [ ] That journey also passes in WebKit, the engine of the app's window (`E2E_BROWSER=webkit node apps/desktop/e2e/run.mjs <screen> --journey "<name>"`)
- [ ] Real-use run, when this touches setup, the map, docs, rules, collecting or the feature flow (docs/testing.md → Real use), on the sparse and the messy repository
- [ ] `node scripts/ratchets.mjs` (no count went up; lower the baseline with `--update` when one fell)

## Risk and how to back out

<!-- What could this break that the tests would not show? Does it change what is stored in the data folder or written to the user's repository? How is it undone: revert this PR, or is there state to clean up? -->

## Not verified

<!-- Write the title and description in English. See CONTRIBUTING.md → Language. -->
