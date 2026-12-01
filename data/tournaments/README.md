# Tournament JSON imports

Each file supplies one eight-player quarterfinal field. The Rust program reads and validates the file before starting simulations. Files are local inputs; running the simulator does not fetch data from the internet.

```sh
cargo run --release --locked -- --tournament data/tournaments/2026/australian-open.json --threads 4
```

Use `--bracket historical` for the observed draw (the import default), `seeded` for this project's theoretical seeded policy, `random` for fresh shuffles, `both` for seeded plus random, or `all` for all three. `--tournament` and `--scenario` are mutually exclusive.

## File format

| Field | Meaning |
| --- | --- |
| `name` | Nonempty event label |
| `players` | Exactly eight objects with unique `name`, positive finite `strength`, and optional positive world `rank` |
| `historical_slots` | Each zero-based player index from 0 to 7, exactly once |
| `strength_model` | Description of how the supplied strengths were chosen |
| `ranking_date` | Optional snapshot date, recorded as a string |
| `surface` | Optional descriptive metadata; does not adjust the model |
| `sources` | Optional list of source URLs |
| `notes` | Optional explanation of assumptions or special events |
| `actual_results` | Optional observed winners and match statuses; used for reporting/evaluation only |

The importer rejects unknown fields rather than silently ignoring misspellings. Strengths may not exceed `f64::MAX / 2`, so adding two cannot overflow. A world rank is metadata; the simulator uses `strength` directly. It does not automatically convert ranks into strengths. JSON does not allow comments.

Adjacent historical slots play quarterfinals. The first two quarterfinal winners meet in one semifinal, and the last two meet in the other. For instance, `[0,3,1,6,2,7,4,5]` means quarterfinals 0–3, 1–6, 2–7, and 4–5. IDs printed in tables and CSV are these indices plus one. The `seeded` policy sorts by strength, retaining original player identity and breaking ties by file order.

Optional `actual_results` contains:

```json
{
  "winners": [0, 2, 5, 7, 0, 5, 0],
  "statuses": ["completed", "completed", "retirement", "completed", "completed", "completed", "completed"]
}
```

This is the Australian Open example with an identity historical draw. Winner entries are player indices in the order QF1, QF2, QF3, QF4, SF1, SF2, final. Each winner must have reached and participated in that match. Statuses must be `completed`, `retirement`, or `walkover`. The simulation never consults these outcomes. Retirements and walkovers still advance players when reconstructing **observed** matchups for evaluation, but are excluded from completed-match scores.

To add an event, copy an existing file, replace its eight players, strengths, draw, and metadata, and replace or remove `actual_results`. Remove observations if the event has not finished. The CLI's actual-champion comparison appears only when a historical bracket and observations are present.

## 2026 men's Grand Slam inputs

These four files were assembled on December 1, 2026. Scope is men's singles from the quarterfinals onward. Strength equals ATP ranking points in the specified opening-week snapshot, which precedes the quarterfinals. These are not live points including that Slam's subsequent progress, nor points after the event. Some snapshots fall after the opening Sunday; the forecast's starting point is the quarterfinals.

| File | Ranking snapshot | Draw and seeded-player point source |
| --- | --- | --- |
| [Australian Open](2026/australian-open.json) | January 19, 2026 | [2026 draw and points-before table](https://en.wikipedia.org/wiki/2026_Australian_Open_%E2%80%93_Men%27s_singles) |
| [Roland Garros](2026/roland-garros.json) | May 25, 2026 | [2026 draw and points-before table](https://en.wikipedia.org/wiki/2026_French_Open_%E2%80%93_Men%27s_singles) |
| [Wimbledon](2026/wimbledon.json) | June 29, 2026 | [Official draw](https://www.wimbledon.com/en_GB/scores/draws/2026_MS_draw.pdf), [points-before table](https://en.wikipedia.org/wiki/2026_Wimbledon_Championships_%E2%80%93_Men%27s_singles) |
| [US Open](2026/us-open.json) | August 31, 2026 | [Official quarterfinal field and pairings](https://www.usopen.org/amp/en_US/news/articles/2026-09-08/2026_us_open_mens_quarterfinals_breakdown.html), [draw and points-before table](https://en.wikipedia.org/wiki/2026_US_Open_%E2%80%93_Men%27s_singles) |

The ranking sources include third-party historical archives; the input files retain those URLs rather than presenting the numbers as an official API export. The seeded-player tables do not contain all unseeded quarterfinalists, so the missing dated points were taken from:

- Roland Garros: the May 25 rows in the [Matteo Arnaldi](https://rankingshub.app/rankings/tennis/men/matteo-arnaldi-it/) and [Matteo Berrettini](https://rankingshub.app/rankings/tennis/men/matteo-berrettini-it/) histories: 586 and 585 points respectively. The [May 25 ranking archive](https://hiyun0727.blogspot.com/2026/05/atp-ranking-20260525.html) also lists those values.
- Wimbledon: the June 29 rows for [Arthur Fery](https://rankingshub.app/rankings/tennis/men/arthur-fery-gb/) and [Jan-Lennard Struff](https://rankingshub.app/rankings/tennis/men/jan-lennard-struff-de/): 547 and 804 points.
- US Open: the [August 31 ranking snapshot](https://www.tennis.esp.br/rankings?circuito=ATP&data=2026-08-31) supplies Botic van de Zandschulp (868), Karen Khachanov (1,050), and Alex Michelsen (1,070), and corroborates the other five players' points. Dots in that Portuguese table are thousands separators.

The Australian Open recorded Musetti's retirement against Djokovic. Roland Garros recorded [Berrettini's retirement against Arnaldi](https://www.rolandgarros.com/en-us/article/2026-edition-berrettini-retires-to-send-arnaldi-into-semis) and [Arnaldi's withdrawal before facing Cobolli](https://www.rolandgarros.com/en-us/article/2026-edition-arnaldi-illness-sends-cobolli-through-to-first-slam-final). The US Open recorded [Blockx's retirement against Khachanov](https://www.usopen.org/en_US/news/articles/2026-09-09/alexander_blockx_on_his_2026_us_open_qf_retirement_it_just_kept_getting_worse.html). These four matches are tagged in the files and excluded from completed-match metrics. Every Wimbledon match from the quarterfinals onward is marked completed.

All simulations assume the eight selected players can play all scheduled matches. This baseline has no injury, surface, fatigue, point-by-point, or set-level model. It has not been tuned to match the observed winners. Adding more trials does not correct a poor strength model.

## Reproduction

```sh
python3 scripts/evaluate_tournaments.py --trials 1000000 --threads 4 --seed 42
```

The script evaluates every JSON file in the input directory, checks sequential/parallel equality for all three policies, and writes results into `results/slams-2026/`. Use `--input-dir` for a different collection and `--out-dir` to preserve previous runs. The manifest saves the SHA-256 hash and sources for each input. To reproduce championship counts, use the same files, seed, code, and `Cargo.lock`. Elapsed times will vary.
