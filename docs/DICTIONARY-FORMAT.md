# Dictionary file format (AWC-DICT 1)

A dictionary is a UTF-8 text file, one JSON object per line. The program ships none.

```json
{"key":"lantern","headword":"LANTERN","pos":"n.","derivation":"F. lanterne, L. lanterna, fr. Gr.","senses":[{"n":1,"text":"A case with clear sides ...","labels":[],"skippable":false},{"n":3,"text":"A lighthouse. [Obs.]","labels":["[Obs.]"],"skippable":true}],"idioms":[{"phrase":"Lantern jaws","text":"long thin jaws.","labels":[],"skippable":false}],"notes":["..."],"synonyms":["Lamp; light; torch."]}
```

| Field | Type | Rule |
|---|---|---|
| `key` | string | required; must be the FIRST field of the line; equals `key_of(key)` |
| `headword` | string | required |
| `pos` | string or null | optional |
| `derivation` | string or null | optional |
| `senses` | list | required, may be empty; each `{n: integer >= 1, text: non-empty string, labels: list of strings (optional), skippable: boolean (optional, default false)}` |
| `idioms` | list | optional; each `{phrase, text, labels, skippable}`. `labels` are shown to the reader. `skippable` is kept in the file format but the program never lets an idiom be skipped (section 7.4) |
| `notes`, `synonyms` | lists of strings | optional |

Several lines may share a key (the same spelling as noun and as verb). They are returned in file order, then in dictionary order.

Reading: a line is examined only if it starts with `{"key":"<wanted key, JSON-escaped>"` or with `{"key": "<wanted key>"` (one space). All wanted keys (the word and its base candidates) are tested in one pass over the file. A matching line that is not valid JSON, is longer than 1,000,000 bytes, or breaks the table above is skipped; after the pass, if any were skipped, print to stderr `awc: warning: N record(s) of <file> for "<key>" are malformed and were skipped`.

`key_of`, exactly as the oracle: accent-fold and lowercase; replace every character that is not alphanumeric, space, hyphen or apostrophe with a space; collapse runs of whitespace; trim.
