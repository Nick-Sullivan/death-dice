# Angus migration: gap analysis

## Context
`angus/` is a browser MVP of a richer Death Dice UI: a pixel-art 3D table, shake-to-roll, CARNAGE MODE (CM: one shared physics table with power-ups), a big-screen TV mode, achievements and unlocks.
- It runs with **no server**. One phone runs `HostGame` ([app.js](../../angus/js/app.js)) and holds the rules, and the other phones connect to it over PeerJS/WebRTC ([net.js](../../angus/js/net.js)).
- Accounts are optional Firebase, and stats are written by each client with nothing checking them.

The goal is to run this UI on the existing infrastructure (API Gateway WebSocket, Lambda, DynamoDB, history to S3, Athena stats) with these requirements:
- **Dice movement and final positions are identical on every screen.**
- Interaction stays fast.
- Several people can roll at once.
- Stats can be recomputed from history.

This version reflects your review comments.

---

## 1. Making every screen show the same thing

### What angus does today (it doesn't meet the requirement)
- **Values:** the host decides them (`rules.js`). Each phone then runs its own cannon.js throw from a shared `seed`, and `labelsFor()` relabels the faces so the decided value lands on top. **The value always matches. The path and resting position don't:**
  - On normal tables only the thrower's phone applies the `aim` ([table.js:289](../../angus/js/table.js), [app.js:775](../../angus/js/app.js)), so other phones play a different throw.
  - The throw sim is fixed-step (1/60 s, [dicegeo.js:189](../../angus/js/dicegeo.js)). But cannon.js and dicegeo call `Math.sin`, `Math.cos`, `Math.atan2` and `Math.acos`, which the JavaScript spec doesn't require to match bit-for-bit across V8, Safari's JavaScriptCore and Firefox. Dice bouncing is chaotic, so differences in the last bit grow into visibly different paths. `throwDice` also retries until the dice land flat, so different browsers can even settle on different retries.
- **CM shared table:** each device runs its own live world, stepped by its own frame clock ([bigscreen.js:920](../../angus/js/bigscreen.js)). Power-ups use each device's own `Math.random()`. The phones drift apart, and the "deciding table" corrects them with poses only **every 2 s while idle**. Motion is never in sync.

**So "server decides the values and sends a seed" is not enough** for consistent movement. My earlier draft was wrong on this.

### Option A, recommended: the server runs the physics and sends recorded frames
Throws, knocks and power-ups are **separate events**, not continuous control. The server can therefore simulate each event to completion and send the resulting motion to everyone.
1. The client sends `rollDice {intensity, aim, perfect}` or `usePower {id, target}`.
2. The server:
   - decides the values with the rules engine;
   - loads the table snapshot from the game item (the exact state of every resting die);
   - simulates the event at a fixed 1/120 s step until everything rests;
   - relabels the faces so the decided values land on top;
   - reads any knocked dice from the final orientations;
   - saves the new snapshot and values.
3. It broadcasts recorded frames: the poses of moving bodies only, at about 30 Hz, quantised to 16-bit.
   - That's roughly 3 dice × 3 s × 30 frames × 14 bytes ≈ 4 KB per throw.
   - A busy CM event is perhaps 10–25 KB. API Gateway's limit is 128 KB per message and it bills per 32 KB.
4. Clients only play the frames back, interpolating between them. **Everyone sees exactly the same motion, by construction.**
   - No browser needs deterministic physics.
   - No browser is trusted.
   - The "deciding table" role and the drift fixes go away.

**Engine (decided: Rust backend):** run **Rapier** inside the Rust game Lambda.
- Port the throw logic from `dicegeo.js` (dice shapes, throw velocities from intensity and aim, the flat-landing check, relabelling faces) and the CM table physics from `bigscreen.js`.
- Only the server simulates, so determinism across engines doesn't matter yet. Rapier's `enhanced-determinism` feature also makes option C possible later.
- Cost is small: about 20 bodies × about 500 steps should take a few ms in Rust. This needs measuring.
- Dice will feel a little different from cannon.js, so the throw constants need tuning against the MVP.

**What this costs:**
- From release to the dice moving takes one round trip, about 150–300 ms, even on the thrower's phone.
- To cover it, show the dice leaving the hand straight away from local animation (`HeldDice` already shows dice under the finger), then blend into the server frames. Or move to option C later.

### Several people rolling at once (CM)
- Every event carries a server timestamp.
- The game item stores:
  - the **last quiet snapshot** (everything at rest);
  - the list of **events since then**, each with its time offset and inputs.
- When event 2 arrives while event 1's dice are still flying, the Lambda **re-runs the sim from the quiet snapshot with both events** at their offsets. The sim always runs on the same engine, so the part before event 2 comes out bit-identical.
- It then broadcasts only the frames after event 2's offset. Clients swap to the new frames from that point with no visible jump.
- Two events arriving together are serialised by the existing optimistic lock and retried. That takes milliseconds, so each person's roll is still effectively simultaneous.
- **Normal mode** (separate areas per player) is simpler: each throw is simulated on its own, and rolls never interact.

### Option C, later: the same physics on the server and in the browser (see §4, Rust)
- Use Rapier, a Rust physics engine. Its `enhanced-determinism` feature gives bit-identical results on native code and in WebAssembly in the browser.
- The thrower's phone could then show its own throw instantly, as a prediction, and the server's identical result confirms it.
- This only pays off if the 150–300 ms delay on release feels bad after A is built.

### Rejected: one browser as the decider, relaying through the server
My earlier draft recommended this only because it ports the MVP's code with the fewest changes. **It fails your requirement:**
- other phones still run their own physics and are corrected every 2 s;
- streaming that one browser's poses at frame rate through API Gateway would be costly and slow;
- the game would depend on one device's connection and honesty.

Running the physics on the server is better on every point except effort.

## 2. Ordering of updates (version numbers)
- **The database does handle concurrency.** Every Game write is conditional on `version` and retried on conflict ([game_store.py](../../lambda/game/layer/python/infrastructure/cloud/game_store.py), [transaction_utils.py](../../lambda/game/layer/python/domain_services/transaction_utils.py)). So simultaneous rolls are already safe, and nobody has to roll in turn.
- **The gap is in delivery.** The `version` isn't included in the `gameState` payload ([notify_game_state_handler.py:57-62](../../lambda/game/layer/python/domain_services/command_handlers/game_state/notify_game_state_handler.py)).
- Lambda A (writes v5) and Lambda B (writes v6) each broadcast on their own, with posts in a serial loop, so a phone can receive v6 and then v5. The full-state message then **rolls the screen back** to the older state.
- **Fix:** add `version` to every push. Clients drop anything older than what they've already shown. Event messages carry the version they produced, so a client that misses one can ask for a resync.
- This makes the state consistent without making play sequential.

## 3. Speed of interaction

**Today:** `rollDice` does, one after another:
- 3 DynamoDB reads, then 1 transactional write;
- **N reads** (one per player or spectator) to find connection IDs;
- **N `post_to_connection`** calls in a serial loop ([client_notifier.py](../../lambda/game/layer/python/infrastructure/cloud/client_notifier.py)).

It runs at the 128 MB default (no `memory_size` is set in [game_lambdas/main.tf](../../terraform/modules/game_lambdas/main.tf)), as 14 separate route Lambdas with nothing kept warm. Estimates, **not measured**:

| Case | Time |
|---|---|
| Warm, 6 people | about 250–450 ms until the last phone has the update |
| Cold start | add about 1 s |

**Fixes, in order of value:**
1. Store `connection_id` on each player in the game item, removing N reads.
2. Send posts in parallel.
3. Raise memory to 1024 MB.
4. Add timing logs per command, to measure before and after.
5. Optionally merge the routes into one Lambda, to cut cold starts.

## 4. Would Rust help?
Where the time goes on a warm roll, estimated:

| Cost | Python now (128 MB) | Python, fixed (1024 MB) | Rust |
|---|---|---|---|
| API Gateway in and out, phone network | 30–100 ms | same | same |
| DynamoDB calls (network-bound) | 4 + N serial | 4 serial | 4 serial |
| post_to_connection (network-bound) | N serial, 20–40 ms each | parallel, about 40 ms total | parallel, about 40 ms total |
| CPU in the Lambda (DI, boto3 marshalling, JSON) | 30–80 ms (CPU throttled at 128 MB) | about 5–15 ms | about 1–3 ms |
| Cold start | 0.5–1.5 s | 0.3–0.8 s | 20–60 ms |

- **Warm:** most of the gain comes from cutting the serial I/O, not from the language. After the fixes, Rust saves perhaps another 10–20 ms per message, which is minor next to phone network time.
- **Cold starts:** Rust removes almost all of the delay, which matters for a game played in bursts. 1024 MB or provisioned concurrency gets Python partway there.
- **The strong reason for Rust is physics, not speed:** Rapier can run the same deterministic sim on the server and in the browser (option C).
- **The cost** is rewriting the whole game backend (mediatr and opyoid DI, handlers, tests).
- **Decision: convert to Rust first** (roadmap batch 1). That gets the near-zero cold starts and lets the physics share a language with the game logic. The I/O fixes in §3 are still needed, since Rust doesn't remove network waits.

## 5. Stats

**What is recorded:** DynamoDB Streams copy every write of the Game item to S3 Parquet as a full snapshot, processed daily. Anything on the Game item can be recomputed later: change [query.sql](../../terraform/modules/analytics_process/query.sql), apply, then run `analytics:backfill`.

**New data must live on the Game item to reach history:**
- per-round `events[]`: throws (inputs and values), power-ups, knocks (from → to), Traitor, laser and fate;
- sips, bench and sub-out;
- CM options;
- a **ruleset version**.

Update [history_schema.py](../../lambda/history/layer/python/history_schema.py) and the Glue struct in [02_athena.tf](../../terraform/modules/analytics_process/02_athena.tf) together, adding fields at the end. Once the server runs the physics, knocks and laser hits come from the server, so stats angus kept only on the client (zaps, wrecks) become recomputable too.

**Today's stats, as you proposed:** keep the daily batch as the source of truth, and add a fast path for the current day.
- **Recommended:** a second consumer on the existing DynamoDB stream. It reacts only when a round finishes (`round_finished` false → true, comparing the old and new images) and writes one small **round-result row per account** to a `TodayRounds` DynamoDB table with a 48 h TTL.
- `/statistics` returns the cached daily totals for processed dates, plus a live sum of today's rows for that account. That's one Query over a few dozen rows, a few ms.
- The daily cache records which `date_id`s it has processed, so a day is never counted twice.
- On-demand reprojection from raw data isn't possible today: today's records sit in SQS (not queryable) and the Game item only holds the current round. The rows above are the cheapest store that can be queried.
- **Downside:** the live path (Python) and the batch path (SQL) are two implementations of the same stats. The daily batch overwrites, so any drift lasts at most a day. Share a definition list and test that they agree.

**Analytics fixes:**
- `rounds_played` and outcome counts undercount: `COUNT(DISTINCT round_id)` is per account per day, not per game.
- There's no dedupe key: store the stream's `SequenceNumber`.
- The cache is additive only: best streak, highest death die and achievements need lifetime or maximum queries, or merge logic in [get_statistics.py](../../lambda/analytics/handler/get_statistics.py).
- Achievements move from the client (angus/Firebase) to the server.

## 6. Other gaps
- **Identity:** `accountId` is taken from the client and not checked ([set_nickname.py:14](../../lambda/game/layer/python/api/websocket/set_nickname.py)), and `/statistics` has `authorization = NONE`. Check the Cognito JWT and attach the authorizer **before unlocks depend on stats**.
- **Rules:** angus differs from the Python engine on purpose:
  - DONT_LOSE for anyone else on 11;
  - cockring hands for any two players on 8;
  - fate holds;
  - `rescore` flattening after knocks;
  - the Traitor pair rule;
  - benching on shower or finish-drink;
  - sub out after 5 losses.

  Port these into `game_engine/` behind the ruleset field.
- **Missing features:** kick, sub-out/bench, `drank`, rename, skins and mats, the big screen as a viewer that isn't a player, CM vote and options, power-up inventory and odds. Each is a new Command plus Handler plus mediator entry.
- **Server timers** for the CM countdown and the fate phase: store `countdown_ends_at` in the game item. A client sends `finalizeRound` once it has passed, and the server checks the time and version. An SQS `DelaySeconds` message acts as backstop. This also resets naturally when a power-up stops the clock.
- **Clients:** make protocol changes additive, so the jQuery and Flutter clients keep working. Make DynamoDB TTL part of the upgrade.
- **Bug in angus:** [app.js:739](../../angus/js/app.js) has a `//` comment in the middle of the line, which also swallows the `break`, so `roundEnd` falls through into `newRound`.

---

## Recommended path
See `roadmap.md`: Rust conversion, then groundwork, then one feature per batch, each tested by you before the next.

## Verification
- `mise run test` with `given_<state>/test_when_<action>.py` tests for each new command, plus a rules-parity test that compares Python with `angus/js/rules.js` on random rounds.
- Physics Lambda tests:
  - the same inputs give byte-identical frames;
  - the decided values always land face-up;
  - re-simulating with a late event leaves the earlier frames unchanged.
- On stage:
  - use the timing logs to compare the round trip before and after phase 1 (target under 200 ms warm for 6 players);
  - point the Playwright scripts in `angus/test/carnage/` at stage, with several browser contexts, and check all screens show identical die poses at rest.
- Stats: after a backfill, check `rounds_played` against counts taken directly from Parquet, and check the live plus daily total matches the next day's batch.
- Terraform applies and backfills touch AWS, so each needs your go-ahead.
