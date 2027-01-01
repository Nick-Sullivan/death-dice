# Angus migration: roadmap

Background and reasoning: [analysis.md](analysis.md).

Each batch gets its own plan. You test and confirm a batch before the next one starts.

Decision: **the game backend is converted to Rust first.** The physics engine is therefore **Rapier in Rust** (on the server, and later as WebAssembly in the browser), not Node plus cannon.js.

Each batch ends with something you can try yourself. "Stage" means you apply it to stage after approving the plan.

| # | Batch | What changes | How you test it |
|---|---|---|---|
| 1 | **Convert the game Lambdas to Rust** | Port `lambda/game` (handlers, rules engine, cloud and local stores, unit tests) to Rust with cargo-lambda. **Same websocket protocol and same DynamoDB item shapes**, so history, analytics and both clients are unaffected. Terraform switches the runtime to `provided.al2023`. | `cargo test` (ported `given_/when_` tests plus a rules-parity test against the Python engine). On stage: play a game with the website and the Flutter app, run `mise run browser:test`, and check history Parquet still matches the Glue schema. |
| 2 | **Backend groundwork** | `version` in every push; `connection_id` stored on players; parallel posts; memory setting; timing logs per command; Cognito JWT check for `accountId`; `/statistics` authorizer; analytics undercount and dedupe fixes; DynamoDB TTL. | CloudWatch timing logs before and after. A spoofed `accountId` is rejected. `/statistics` without a token returns 401. Backfilled `rounds_played` matches counts taken from Parquet. Existing clients still work. |
| 3 | **Angus UI on the AWS backend (normal mode, local animation)** | A new client, `website2/`, built fresh on angus's look and 3D dice (angus itself stays as untouched reference): a websocket client, a lobby, create and join via the backend, served from S3 by terraform at `/deathdice/` on the hot spaghetti domain. Dice values come from the server and are still animated on each phone. | Play on two or three phones against stage: join with a code, roll, finish rounds, reconnect after closing a tab. |
| 4 | **Server physics, normal mode** | A Rapier throw sim in the Rust backend; `rollDice` broadcasts recorded frames; angus plays frames back instead of simulating. | Several phones side by side show identical throws and resting dice. Playwright compares die poses at rest across browsers. |
| 5 | **Angus house rules** | DONT_LOSE, cockring hands on any two 8s, and benching on shower or finish-drink, with I'm Back Baby. In every game: no ruleset field. | Unit tests, plus rigged-dice nicknames on stage to force each case. |
| 6 | **Player management** | Sub-out (any time), kick (by anyone), `drank` (tap the mug), rename. Skins and mats are done (8b locks them). | Try each from the phones on stage. |
| 7 | **Big screen** | A TV or laptop starts or joins a game without being a player. It shows everyone's area beside the code, a QR code and the scores, and each phone then shows only its own area. | Start one on a laptop, join from two phones and play. The phones don't give results away early. |
| 8a | **Live stats** | The game saves each finished round for the accounts in it. A nightly job adds history to each account's total, and a full replay can recount everything, all with the same Rust code. Rounds with one player don't count. | Play a round logged in and see it in Stats straight away. The totals match an independent recount of history. |
| 8b | **Achievements** | Achievements on the server, which lock the skins and mats they unlock (past games count). Browser players get the starters. Remove the old Athena stats. | An unlock pops up as you earn it. Locked looks can't be picked. |
| 9 | **CARNAGE MODE: shared table** | Snapshot plus event re-simulation on the server, with concurrent throws; knocks read from the server sim. | Several phones throw at once into one table, and every screen matches throughout. |
| 10+ | **CARNAGE MODE power-ups**, a few per batch | Inventory and odds on the server; each power-up becomes a server physics event. | Force each power-up from a test panel on stage. |
| 11 | **CM countdown and fate rolls** | `countdown_ends_at`, `finalizeRound`, an SQS backstop, and the fate phase. | Countdown resets when a power-up is used; a held snake-eyes or shower decides at round end. |
| 12 | *(optional)* **Instant throws on the thrower's phone** | Rapier as WebAssembly in the browser predicts the thrower's own throw. | The throw starts with no delay and matches the server frames. |

Batch order after 2 can change. Batches 4 and 5 are independent of each other.
