# The config file

`<data>/awc-config.json` is optional. It can set three settings without a rebuild. A field that is missing, or that is not the right type, keeps its default (a warning is printed on stderr for a field of the wrong type).

Precedence for every setting: command-line flag, then environment variable, then this file, then the default.

```json
{
  "min_sentences": 3,
  "min_idiom_sentences": 3,
  "overlap": 0.60
}
```

| Field | What it sets | Default | Allowed |
|---|---|---|---|
| `min_sentences` | the floor of accepted sentences per definition | 3 | a whole number, 3 or more |
| `min_idiom_sentences` | the floor of accepted sentences per idiom | 3 | a whole number, 3 or more |
| `overlap` | the share of a definition's words a sentence may use (S4a) | 0.60 | 0.30 to 0.90 |

The floors are the program's, not the source's: the source says to keep making sentences until the meaning is clear, and this program cannot tell when that is, so the student says so with `concept_clear`.

There is no setting that lets a derived word, a plural, a possessive or a verb ending stand for the word; no setting that lets an idiom be skipped; and no setting that leaves out the context line. Those are the procedure — *The Scientology Handbook*, "Clearing Words", steps 2, 3 and 5 — not preferences. The words "likely" and "like" are two different words.
