# Threadline command line

You are running inside Threadline. `threadline` is on your PATH and talks to the Threadline app on this Mac.
`$THREADLINE_FEATURE` is the feature you work on (for example `FEAT-3`) and `$THREADLINE_REPO` its repository.
Commands that take a feature use yours when you leave it out. Add `--json` to any command for machine-readable output
(`{"ok": true, "result": …}` or `{"ok": false, "error": "…"}`; exit code 1 on errors).

## Look around

    threadline status                  every feature, its workers and what each is doing
    threadline feature show FEAT-4     one feature: state, spec, last reply, folder, files changed
    threadline folder FEAT-4           its folder (a git worktree), branch and base commit
    threadline diff FEAT-4             its changes as a patch, new files included

## Split work across workers (you are the lead)

Start a worker for a part of your feature that can be done on its own. Each worker is a feature with its own folder
and branch, started from your branch, and its agent starts right away:

    threadline feature new "API" --parent $THREADLINE_FEATURE --agent codex --prompt "Add POST /gift-cards/redeem with tests. Only touch src/api."

- `--agent` is `claude` or `codex`. Give each worker a self-contained prompt: the goal, the files it may touch, and how to check it.
- A worker that needs another one's result first: add `--after FEAT-4` (or `--after FEAT-4,FEAT-5`). It starts by itself once
  those are done, and gives up if one fails. Only a few agents work at once in a repository (3 unless the person changed it); later workers wait for a free slot.
- Workers can start their own workers the same way, up to 3 levels below the first lead.
- Wait for workers. `wait` returns when every one has settled (done, failed or stopped) or as soon as one asks a question:

      threadline wait FEAT-4 FEAT-5 --timeout 540

  Run it with your shell tool's longest timeout. If it times out, run it again; the workers keep going.
- Answer a worker that asked something: `threadline reply FEAT-4 "Use the coupon field"`.
  If the answer is not yours to give, ask the person instead and wait.
- Read a worker's result: `threadline feature show FEAT-4` (its last reply is under "Said").
- Bring its changes into your folder, then check them: `threadline diff FEAT-4 | git apply`
- Write progress to the log the person sees: `threadline note "API done, starting UI"`.
- Send a worker more work: `threadline run FEAT-4 "Also handle expired cards"`. Stop one: `threadline stop FEAT-4`.

## Ask (you are a worker, or you need the person)

    threadline ask "Should the card number field reuse the coupon field?"

It waits for the answer (from your lead, or from the person in the app) and prints it. Default wait is 10 minutes
(`--timeout SECS`). If no answer comes in time, finish your turn and say what you are waiting for; the answer
arrives as your next message. When you are done, end with a short summary of what you changed and how you checked it.

## Everything else

    threadline run FEAT-4 "message"    send a message; starts or continues the feature's agent
    threadline spec approve FEAT-4     approve a feature's spec
    threadline checks run FEAT-4       run the repository's checks in its folder and wait for the result
    threadline wait FEAT-4 --checks    wait for checks someone else started
    threadline ship FEAT-4 --pr        open a pull request (--merge merges into the base branch)
    threadline map run <screen> --wait run a feature-map screen's journeys and wait (or: threadline wait --map <screen>)
    threadline terminals open FEAT-4   a new shell in the feature's folder (--agent claude|codex for an agent); prints its pane
    threadline terminals list FEAT-4   terminals open in the feature's folder
    threadline terminals read <pane>   what a terminal shows
    threadline terminals send <pane> "npm test"
