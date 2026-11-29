# The config file

`<data>/awc-config.json` is optional. It can set three settings without a rebuild. A field that is missing, or that is not the right type, keeps its default (a warning is printed on stderr for a field of the wrong type).

Precedence for every setting: command-line flag, then environment variable, then this file, then the default.

```json
{
  "min_sentences": 3,
  "min_idiom_sentences": 3,
  "overlap": 0.60,
  "dictionary": "simple",
  "word_chain_threshold": 3
}
```

| Field | What it sets | Default | Allowed |
|---|---|---|---|
| `min_sentences` | the floor of accepted sentences per definition | 3 | a whole number, 3 or more |
| `min_idiom_sentences` | the floor of accepted sentences per idiom | 3 | a whole number, 3 or more |
| `overlap` | the share of a definition's words a sentence may use (S4a) | 0.60 | 0.30 to 0.90 |
| `dictionary` | the dictionary whose senses are cleared: `simple`, `wiktionary`, `webster`, or the file name of any installed dictionary | the simplest installed | a name `awc dicts` lists |
| `word_chain_threshold` | words cleared inside definitions in one clearing before the switch notice is given, once | 3 | a whole number, 1 or more |

The dictionary can be chosen without a config file too: `awc clear WORD --use simple`, or `AWC_USE=simple`. Precedence is the same as every other setting: the flag, then the environment variable, then this file, then the default. `awc dicts` shows what is installed and which one is in use.

The source's rule is not a setting: when the chosen dictionary sends the student into many other words, the program says once to get a simpler dictionary and offers the next simpler one installed (The Scientology Handbook, "Clearing Words", step 7).

The floors are the program's, not the source's: the source says to keep making sentences until the meaning is clear, and this program cannot tell when that is, so the student says so with `concept_clear`.

There is no setting that lets a derived word, a plural, a possessive or a verb ending stand for the word; no setting that lets an idiom be skipped; and no setting that leaves out the context line. Those are the procedure — *The Scientology Handbook*, "Clearing Words", steps 2, 3 and 5 — not preferences. The words "likely" and "like" are two different words.
